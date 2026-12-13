mod browser;
mod policy;

use aauth_protocol::discovery::{KeyResolver, NoKeys};
use aauth_protocol::httpsig::{self, Incoming, VerifyOptions};
use aauth_protocol::jwk::{Algorithm, Jwks};
use aauth_protocol::metadata::dwk;
use aauth_protocol::token::{verify_token, VerifyTokenOptions};
use aauth_protocol::{TokenKind, VerifiedToken};
use wasm_bindgen::prelude::*;
use worker::*;

#[wasm_bindgen(module = "/src/rs256.js")]
extern "C" {
    #[wasm_bindgen(catch, js_name = verifyRs256Get)]
    async fn verify_rs256_get(request: &web_sys::Request) -> std::result::Result<JsValue, JsValue>;
}

// B2: only this provider can vouch for an agent in the demo.
struct DemoProvider {
    issuer: String,
    keys: Jwks,
}

#[worker::async_trait::async_trait]
impl KeyResolver for DemoProvider {
    async fn jwks(&self, issuer: &str, document: &str) -> aauth_protocol::Result<Jwks> {
        if issuer == self.issuer && document == dwk::AGENT {
            return Ok(self.keys.clone());
        }
        Err(aauth_protocol::Error::Discovery(
            "Untrusted agent provider".into(),
        ))
    }
}

fn page_view(path: &str) -> Option<&'static str> {
    match path {
        "/" => Some(include_str!(concat!(env!("OUT_DIR"), "/home.json"))),
        "/portfolio" => Some(include_str!(concat!(env!("OUT_DIR"), "/portfolio.json"))),
        "/career" => Some(include_str!(concat!(env!("OUT_DIR"), "/career.json"))),
        "/contact" => Some(include_str!(concat!(env!("OUT_DIR"), "/contact.json"))),
        _ => None,
    }
}

struct Visit {
    caller: &'static str,
    agent_id: Option<i64>,
}

#[event(fetch)]
async fn fetch(req: Request, env: Env, _ctx: Context) -> Result<Response> {
    let path = req.path();
    let method = req.method();
    let route = match path.as_str() {
        "/health" | "/session" | "/.well-known/aauth-resource.json" => path.as_str(),
        page if page_view(page).is_some() => page,
        asset
            if include_str!(concat!(env!("OUT_DIR"), "/asset-paths.txt"))
                .lines()
                .any(|p| p == asset) =>
        {
            "asset"
        }
        _ => "unknown",
    };
    let mut visit = Visit {
        caller: "unsigned",
        agent_id: None,
    };
    let mut reply = match dispatch(req, &env, route, &mut visit).await {
        Ok(reply) => reply,
        Err(_) => Response::error("Gateway temporarily unavailable", 503)?,
    };
    reply
        .headers_mut()
        .set("Cache-Control", "private, no-store")?;
    console_log!(
        "{}",
        serde_json::json!({"time":Date::now().as_millis()/1000, "route":route,
        "caller":visit.caller, "status":reply.status_code(), "agent_id":visit.agent_id})
    );
    if method == Method::Head {
        return Ok(reply.into_parts().0.empty());
    }
    Ok(reply)
}

async fn dispatch(req: Request, env: &Env, route: &str, visit: &mut Visit) -> Result<Response> {
    if route == "unknown" {
        return Response::error("Not found", 404);
    }
    if route == "/session" {
        if req.method() != Method::Post {
            return method_denied("POST");
        }
        return browser::session(req, env).await;
    }
    if !matches!(req.method(), Method::Get | Method::Head) {
        return method_denied("GET, HEAD");
    }
    if route == "/health" {
        return Response::ok("OK");
    }
    if route == "/.well-known/aauth-resource.json" {
        return Response::from_json(
            &serde_json::json!({"issuer":env.var("RESOURCE_ISSUER")?.to_string(),"access_mode":"agent-token"}),
        );
    }
    let headers = req.headers();
    let signed = headers.has("Signature-Key")?
        || headers.has("Signature-Input")?
        || headers.has("Signature")?;
    let view = page_view(route);
    if signed {
        visit.caller = "unverified_agent";
        return agent_read(&req, env, view, visit).await;
    }
    if browser::admitted(&req, env)? {
        visit.caller = "browser_session";
        return browser::asset(&req, env, view.is_some()).await;
    }
    let wants_html = headers
        .get("Accept")?
        .unwrap_or_default()
        .split(',')
        .any(|item| {
            item.split(';')
                .next()
                .is_some_and(|mime| mime.trim().eq_ignore_ascii_case("text/html"))
        });
    if view.is_some() && wants_html {
        return challenge(browser::form(env, route)?);
    }
    agent_challenge()
}

fn method_denied(allow: &str) -> Result<Response> {
    let mut reply = Response::error("Method not allowed", 405)?;
    reply.headers_mut().set("Allow", allow)?;
    Ok(reply)
}

async fn agent_read(
    req: &Request,
    env: &Env,
    view: Option<&str>,
    visit: &mut Visit,
) -> Result<Response> {
    let provider = DemoProvider {
        issuer: env.var("TRUSTED_AGENT_ISSUER")?.to_string(),
        keys: serde_json::from_str(include_str!("demo-provider-jwks.json"))
            .map_err(|_| Error::RustError("Cannot read demo provider keys".into()))?,
    };
    let url = req.url()?;
    let origin = url.origin().ascii_serialization();
    let (_, authority) = origin
        .split_once("://")
        .ok_or_else(|| Error::RustError("Expected an HTTP origin".into()))?;
    let method = req.method().to_string();
    let incoming_headers = httpsig::header_map(&req.headers().entries().collect::<Vec<_>>())
        .map_err(|_| Error::RustError("Invalid request headers".into()))?;
    let incoming = Incoming {
        method: &method,
        authority,
        path: url.path(),
        query: url.query(),
        headers: &incoming_headers,
        body: None,
    };
    let resource_issuer = env.var("RESOURCE_ISSUER")?.to_string();
    let token = match verify_agent(req, &incoming, &resource_issuer, &provider).await {
        Ok(token) => token,
        Err(error) => {
            let mut reply = agent_challenge()?;
            match error {
                aauth_protocol::Error::Signature(e) => reply
                    .headers_mut()
                    .set("Signature-Error", &e.header_value())?,
                aauth_protocol::Error::Token(e) => {
                    return challenge(Response::from_json(&serde_json::json!({"error": e.code}))?);
                }
                _ => {}
            }
            return Ok(reply);
        }
    };
    visit.caller = "verified_agent";
    let Some(view) = view else {
        return Response::error("This asset requires a browser session", 403);
    };
    if let Some(denial) = policy::check(env, &token, &mut visit.agent_id).await? {
        return Ok(denial);
    }
    let mut reply = Response::ok(view)?;
    reply
        .headers_mut()
        .set("Content-Type", "application/json")?;
    Ok(reply)
}

// B3: verify the signed GET, then verify the provider's token for its signing key.
async fn verify_agent(
    req: &Request,
    incoming: &Incoming<'_>,
    resource: &str,
    provider: &DemoProvider,
) -> aauth_protocol::Result<VerifiedToken> {
    // The Worker clock supplies Unix milliseconds. AAuth expects seconds.
    let now = (Date::now().as_millis() / 1000) as i64;
    let options = VerifyOptions {
        now,
        max_clock_skew: 60,
        require_content_digest: false,
        algorithms: vec![Algorithm::Ed25519, Algorithm::Es256],
    };
    let (jwt, thumbprint): (String, String) =
        match httpsig::verify(incoming, &options, &NoKeys).await {
            Ok(signature) => {
                let jwt = signature.jwt().ok_or_else(|| {
                    aauth_protocol::SignatureError::new(
                        "unsupported_scheme",
                        "Expected a signed agent token",
                    )
                })?;
                (jwt.to_owned(), signature.thumbprint)
            }
            // The CLI signs the GET with RS256, which the pinned Rust crate cannot verify.
            Err(error) if error.code == "unsupported_algorithm" => {
                let proof = verify_rs256_get(req.inner()).await.map_err(|_| {
                    aauth_protocol::SignatureError::new(
                        "invalid_signature",
                        "RS256 verification failed",
                    )
                })?;
                serde_wasm_bindgen::from_value(proof)
                    .map_err(|_| aauth_protocol::Error::Invalid("Invalid request proof".into()))?
            }
            Err(error) => return Err(error.into()),
        };
    let options = VerifyTokenOptions {
        jwt: &jwt,
        http_signature_thumbprint: &thumbprint,
        resource,
        accept: &[TokenKind::Agent],
        now,
        clock_tolerance: 60,
    };
    Ok(verify_token(&options, provider).await?)
}

fn agent_challenge() -> Result<Response> {
    let body = std::collections::BTreeMap::from([(
        "message",
        "Sign this request with your AAuth agent token",
    )]);
    challenge(Response::from_json(&body)?)
}

fn challenge(response: Response) -> Result<Response> {
    let mut response = response.with_status(401);
    let headers = response.headers_mut();
    headers.set("AAuth-Requirement", "requirement=agent-token")?;
    headers.set(
        "Link",
        r#"</.well-known/aauth-resource.json>; rel="aauth-resource""#,
    )?;
    headers.set("Cache-Control", "private, no-store")?;
    Ok(response)
}
