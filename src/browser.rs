use hmac::{Hmac, Mac};
use sha2::Sha256;
use worker::*;

const COOKIE: &str = "__Host-portfolio";
const LIFETIME: u64 = 900;
const TEST_KEY: &str = "1x00000000000000000000AA";
const TEST_SECRET: &str = "1x0000000000000000000000000000000AA";

fn session_mac(env: &Env) -> Result<Hmac<Sha256>> {
    let key = hex::decode(env.secret("SESSION_SIGNING_SECRET")?.to_string())
        .map_err(|_| Error::RustError("Invalid session key".into()))?;
    if key.len() < 32 {
        return Err(Error::RustError("Session key requires 32 bytes".into()));
    }
    Hmac::new_from_slice(&key).map_err(|_| Error::RustError("Invalid session key".into()))
}

pub fn admitted(req: &Request, env: &Env) -> Result<bool> {
    let cookies = req.headers().get("Cookie")?.unwrap_or_default();
    let Some(value) = cookies
        .split(';')
        .map(str::trim)
        .filter_map(|field| field.split_once('='))
        .find(|(name, _)| *name == COOKIE)
        .map(|(_, value)| value)
    else {
        return Ok(false);
    };
    let Some((expiry, tag)) = value.split_once('.') else {
        return Ok(false);
    };
    let Ok(tag) = hex::decode(tag) else {
        return Ok(false);
    };
    let mut mac = session_mac(env)?;
    mac.update(expiry.as_bytes());
    Ok(mac.verify_slice(&tag).is_ok()
        && expiry
            .parse::<u64>()
            .is_ok_and(|deadline| deadline > Date::now().as_millis() / 1000))
}

pub fn form(env: &Env, page: &str) -> Result<Response> {
    let key = env.var("TURNSTILE_SITE_KEY")?.to_string();
    if key.is_empty()
        || !key
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
    {
        return Err(Error::RustError("Invalid widget site key".into()));
    }
    Response::from_html(
        include_str!("browser-check.html")
            .replace("{{sitekey}}", &key)
            .replace("{{page}}", page),
    )
}

pub async fn session(mut req: Request, env: &Env) -> Result<Response> {
    let url = req.url()?;
    let origin = url.origin().ascii_serialization();
    let local = matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
    if req.headers().get("Origin")?.as_deref() != Some(origin.as_str())
        || (!local
            && (url.scheme() != "https" || env.var("RESOURCE_ISSUER")?.to_string() != origin))
    {
        return Response::error("Unexpected form origin", 403);
    }
    let Ok(fields) = req.form_data().await else {
        return Response::error("Expected a browser check form", 400);
    };
    let token = fields
        .get_field("cf-turnstile-response")
        .unwrap_or_default();
    if token.is_empty() || token.len() > 2048 {
        return Response::error("Complete the browser check first", 400);
    }
    let secret = env.secret("TURNSTILE_SECRET")?.to_string();
    let use_test_pair =
        local && secret == TEST_SECRET && env.var("TURNSTILE_SITE_KEY")?.to_string() == TEST_KEY;
    let mut options = RequestInit::new();
    options.with_method(Method::Post);
    options.headers.set("Content-Type", "application/json")?;
    options.with_body(Some(
        serde_json::json!({"secret":secret,"response":token})
            .to_string()
            .into(),
    ));
    let check = Request::new_with_init(
        "https://challenges.cloudflare.com/turnstile/v0/siteverify",
        &options,
    )?;
    let mut upstream = Fetch::Request(check).send().await?;
    if !(200..300).contains(&upstream.status_code()) {
        return Response::error("Browser check unavailable", 503);
    }
    let result: serde_json::Value = upstream.json().await?;
    let hostname = result["hostname"].as_str();
    let valid_widget = if use_test_pair {
        hostname == Some("example.com")
    } else {
        hostname == url.host_str() && result["action"].as_str() == Some("portfolio")
    };
    if result["success"] != true || !valid_widget {
        return Response::error("Browser check failed. Reload the page and try again.", 403);
    }
    let expiry = (Date::now().as_millis() / 1000 + LIFETIME).to_string();
    let mut mac = session_mac(env)?;
    mac.update(expiry.as_bytes());
    let tag = hex::encode(mac.finalize().into_bytes());
    let dest = fields.get_field("return_to").unwrap_or_default();
    let dest = if super::page_view(&dest).is_some() {
        &dest
    } else {
        "/portfolio"
    };
    let mut reply = Response::empty()?.with_status(303);
    reply.headers_mut().set("Location", dest)?;
    reply.headers_mut().set(
        "Set-Cookie",
        &format!(
            "{COOKIE}={expiry}.{tag}; Path=/; Secure; HttpOnly; SameSite=Lax; Max-Age={LIFETIME}"
        ),
    )?;
    Ok(reply)
}

pub async fn asset(req: &Request, env: &Env, page: bool) -> Result<Response> {
    let mut url = req.url()?;
    if page {
        url.set_path("/");
    }
    url.set_query(None);
    let mut options = RequestInit::new();
    options.with_method(req.method());
    // Fresh request: the ASSETS binding receives no cookie or signature headers.
    let reply = env
        .assets("ASSETS")?
        .fetch(url.to_string(), Some(options))
        .await?;
    let headers = reply.headers().clone();
    Ok(reply.with_headers(headers))
}
