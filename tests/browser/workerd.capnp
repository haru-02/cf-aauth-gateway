using W = import "/workerd/workerd.capnp";
const gateway :W.Worker = (
  compatibilityDate = "2026-11-29",
  modules = [(name="index.js", esModule=embed "../../build/index.js"), (name="index_bg.wasm", wasm=embed "../../build/index_bg.wasm")],
  globalOutbound = "siteverify",
  bindings = [
    (name="ASSETS", service=(name="files", entrypoint="AssetWorker")),
    (name="RESOURCE_ISSUER", text="https://portfolio.example"),
    (name="TRUSTED_AGENT_ISSUER", text="https://haru-02-aauth-agent.pages.dev"),
    (name="TURNSTILE_SITE_KEY", text="fixture"),
    (name="TURNSTILE_SECRET", text="fixture-secret"),
    (name="SESSION_SIGNING_SECRET", text="0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef")
  ]
);
const config :W.Config = (services=[
  (name="suite", worker=(compatibilityDate="2026-11-29", modules=[(name="suite.mjs", esModule=embed "suite.mjs")], bindings=[(name="SITE",service="gateway")])),
  (name="gateway", worker = .gateway),
  (name="siteverify", worker=(compatibilityDate="2026-11-29", modules=[(name="siteverify.mjs", esModule=embed "siteverify.mjs")])),
  (name="files", assets=(path="../../portfolio/dist", config="{\"run_worker_first\":true}",userWorker="gateway"))
]);
