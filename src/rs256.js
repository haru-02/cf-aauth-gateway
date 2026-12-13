import { isInnerList, parseDictionary, verify } from "@hellocoop/httpsig";

// Section B accepts an agent token carried by a signed, bodyless GET.
// Every public key used here must come from the token's confirmation key.
const verificationOptions = {
  supportedAlgorithms: ["RS256"],
  maxClockSkew: 60,
  keyResolver: {
    resolveKey() { throw new Error("Remote signature keys are disabled"); },
  },
};

export async function verifyRs256Get(request) {
  const url = new URL(request.url);
  const result = await verify({
    method: request.method,
    authority: url.host,
    path: url.pathname,
    query: url.search.slice(1),
    headers: request.headers,
  }, verificationOptions);

  if (!result.verified || result.keyType !== "jwt" || result.publicKey.kty !== "RSA") {
    throw new Error("Expected a verified RSA signature with an agent token");
  }

  // The signature library checks the bytes. Enforce this route's required
  // coverage and lifetime on the same signature label that it verified.
  const input = parseDictionary(request.headers.get("signature-input")).get(result.label);
  if (!input || !isInnerList(input)) throw new Error("Missing signature input");
  const [items, params] = input;
  const components = items.map(([name]) => name);
  const required = ["@method", "@authority", "@path", "signature-key"];
  if (!required.every(name => components.includes(name))) throw new Error("Incomplete signature");
  const now = Math.floor(Date.now() / 1000);
  const created = params.get("created");
  const expires = params.get("expires");
  if (!Number.isSafeInteger(created) || Math.abs(now - created) > 60 ||
      (params.has("expires") && (!Number.isSafeInteger(expires) || expires < now))) {
    throw new Error("Invalid signature lifetime");
  }
  if (params.has("alg") && String(params.get("alg")) !== "rsa-v1_5-sha256") {
    throw new Error("Signature algorithm disagrees with the key");
  }

  // Rust verifies the JWT with the pinned provider and binds it to this thumbprint.
  return [result.jwt.raw, result.thumbprint];
}
