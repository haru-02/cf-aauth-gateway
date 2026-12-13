use aauth_protocol::VerifiedToken;
use serde::Deserialize;
use worker::*;

#[derive(Deserialize)]
struct Decision {
    id: i64,
    status: u16,
    retry_after: u64,
}

/// Charge one verified read. None admits it; a response explains a denial.
pub async fn check(
    env: &Env,
    token: &VerifiedToken,
    agent_id: &mut Option<i64>,
) -> Result<Option<Response>> {
    let db = env.d1("REGISTRY")?;
    let now = (Date::now().as_millis() / 1000) as f64;
    let args = [
        token.iss.as_str().into(),
        token.sub.as_str().into(),
        now.into(),
    ];
    let queries = [
        include_str!("policy/register.sql"),
        include_str!("policy/reset.sql"),
        include_str!("policy/count.sql"),
        include_str!("policy/decision.sql"),
    ];
    let statements = queries
        .iter()
        .map(|sql| db.prepare(*sql).bind(&args))
        .collect::<Result<Vec<_>>>()?;
    // Returning the decision in the same transaction keeps concurrent reads in order.
    let results = db.batch(statements).await?;
    if results.len() != queries.len() || results.iter().any(|result| !result.success()) {
        return Err(Error::RustError("Incomplete registry transaction".into()));
    }
    let rows = results[3].results::<Decision>()?;
    let (mut reply, wait) = match rows.as_slice() {
        [] => (
            Response::error("Provider enrollment limit reached", 429)?,
            Some(60),
        ),
        [row] => {
            *agent_id = Some(row.id);
            match row.status {
                200 => return Ok(None),
                403 => (Response::error("Agent access suspended", 403)?, None),
                429 => (
                    Response::error("Try again later", 429)?,
                    Some(row.retry_after),
                ),
                _ => return Err(Error::RustError("Unexpected registry status".into())),
            }
        }
        _ => return Err(Error::RustError("Duplicate registry identity".into())),
    };
    if let Some(seconds) = wait {
        reply
            .headers_mut()
            .set("Retry-After", &seconds.to_string())?;
    }
    reply
        .headers_mut()
        .set("Cache-Control", "private, no-store")?;
    Ok(Some(reply))
}
