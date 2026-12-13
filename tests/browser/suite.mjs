function check(condition, label) {
  if (!condition) throw new Error(label);
}

export default {
  async test(_, env) {
    const origin = "https://portfolio.example";
    async function visit(path, options, expected) {
      const r = await env.SITE.fetch(origin + path, {redirect:"manual", ...options});
      check(r.status === expected, path + " expected " + expected + ", got " + r.status);
      check(r.headers.get("Cache-Control") === "private, no-store", "cache policy");
      return new Response(await r.arrayBuffer(), {status:r.status, headers:r.headers});
    }
    function submit(token, dest, expected, from = origin) {
      return visit("/session", {
        method: "POST", headers: { Origin: from, "Content-Type": "application/x-www-form-urlencoded" },
        body: new URLSearchParams({ "cf-turnstile-response": token, return_to: dest }).toString(),
      }, expected);
    }
    const form = await visit("/career", {headers:{Accept:"text/html"}}, 401);
    check((await form.text()).includes('value="/career"'), "deep-link challenge");
    check(form.headers.has("AAuth-Requirement"), "agent discovery");
    check((await (await visit("/career", {}, 401)).json()).message, "machine challenge");
    await submit("", "/career", 400);
    for (const token of ["invalid", "wrong-host", "wrong-action"]) {
      check(!(await submit(token, "/career", 403)).headers.has("Set-Cookie"), "rejected proof");
    }
    await submit("outage", "/career", 503);
    await submit("cross-site", "/career", 403, "https://other.example");
    const accepted = await submit("passing", "/career", 303);
    check(accepted.headers.get("Location") === "/career", "safe deep link");
    await submit("passing", "/career", 403);
    check((await submit("fallback", "//other.example", 303)).headers.get("Location") === "/portfolio", "fallback");
    const setCookie = accepted.headers.get("Set-Cookie");
    for (const part of ["__Host-portfolio=", "Path=/", "Secure", "HttpOnly", "SameSite=Lax", "Max-Age=900"])
      check(setCookie.includes(part), "cookie " + part);
    const cookie = setCookie.split(";")[0];
    const options = {headers:{Cookie:cookie}};
    let html;
    for (const path of ["/", "/career", "/contact", "/portfolio"]) {
      html = await (await visit(path, options, 200)).text();
      check(html.includes('id="app"'), "Vue entry at " + path);
    }
    const jsPath = html.match(/src="([^"]+\.js)"/)[1];
    const script = await visit(jsPath, options, 200);
    check(script.headers.get("content-type").includes("javascript"), "script media type");
    check((await script.text()).length > 0, "script contents");
    await visit(jsPath, {}, 401);
    await visit("/assets/missing.js", options, 404);
    await visit("/missing", options, 404);
    await visit("/portfolio", {headers:{Cookie:cookie+"0"}}, 401);
    await visit("/portfolio", {headers:{Cookie:cookie,Signature:"demo"}}, 401);
    const head = await visit("/portfolio", {...options, method:"HEAD"}, 200);
    check((await head.text()).length === 0, "empty HEAD");
    const deniedMethod = await visit("/contact", {method:"POST"}, 405);
    check(deniedMethod.headers.get("Allow") === "GET, HEAD", "method policy");
    const key = await crypto.subtle.importKey("raw", Uint8Array.fromHex("0123456789abcdef".repeat(4)), {name:"HMAC",hash:"SHA-256"}, false, ["sign"]);
    const tag = await crypto.subtle.sign("HMAC",key,new TextEncoder().encode("1"));
    await visit("/career", {headers:{Cookie:"__Host-portfolio=1."+new Uint8Array(tag).toHex()}}, 401);
  }
};
