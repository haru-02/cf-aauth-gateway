// Offline stand-in for the HTTPS service. Only the test runtime routes fetch here.
const used = new Set();
export default {
  async fetch(request) {
    const { response: token, secret } = await request.json();
    if (request.url !== "https://challenges.cloudflare.com/turnstile/v0/siteverify" ||
        request.method !== "POST" || secret !== "fixture-secret" || token === "outage")
      return new Response(null, { status: 503 });
    const success = token !== "invalid" && !used.has(token);
    used.add(token);
    return Response.json({
      success,
      hostname: token === "wrong-host" ? "another.example" : "portfolio.example",
      action: token === "wrong-action" ? "other" : "portfolio",
    });
  },
};
