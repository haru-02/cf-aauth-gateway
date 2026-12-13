# AAuth Portfolio Gateway

A Rust Worker on Cloudflare controls how browsers and AI agents read Rahul’s portfolio. At `/career`, a visitor who completes a Turnstile check sees the Vue career page. An agent that signs the same request with an AAuth identity gets a JSON array of roles, companies, and employment dates under `experience`. Both views come from the same portfolio source at build time. [Staging career page](https://haru-portfolio-staging.rahulbalaji78.workers.dev/career)

## How an agent earns a read

The Worker is the **resource server**. The **agent provider** vouches for an agent by signing a token that identifies the agent and its request-signing key. The **agent** then uses the corresponding private key to sign its HTTP request. The staging Worker trusts one provider whose metadata and public keys are hosted on Cloudflare Pages. It verifies tokens against a copy of those public keys bundled with the Worker.

```mermaid
sequenceDiagram
    participant A as Agent
    participant W as Gateway Worker
    participant D as D1 registry
    A->>W: GET /career
    W-->>A: 401 with AAuth requirement and discovery link
    A->>W: Signed GET /career with agent token
    W->>W: Verify request signature, provider token and key binding
    W->>D: Register identity if new and check allowance
    D-->>W: Admission decision
    alt Read allowed
        W-->>A: 200 with experience JSON
    else Allowance exhausted
        W-->>A: 429 with Retry-After
    else Identity suspended or blocked
        W-->>A: 403 Forbidden
    end
```

An agent that already knows the requirement can sign its first request. D1 identifies it by the verified provider and agent ID, so the same identity shares one allowance across all four routes. The first admitted read enrolls the agent and counts toward its allowance in the same D1 transaction.

## What a browser sees

A first visit with `Accept: text/html` gets a Turnstile form. The Worker validates the submitted result with Cloudflare, issues a signed 15-minute session cookie, and redirects the visitor to the page they opened. It checks that cookie again before serving the Vue app, its JavaScript, or its images from Workers Static Assets. These checks apply to the Worker hostname. A separately hosted GitHub Pages copy has its own entry point.

| Route | JSON returned to an admitted agent |
| --- | --- |
| `/` | Bio and links to portfolio sections |
| `/career` | Role, company, and period for each position |
| `/portfolio` | Project names, summaries, stacks, and available repository or demo links |
| `/contact` | Selected public contact links |

## What happens on the fourth read

Each verified identity gets three reads per 60-second window. Its fourth request receives `429` with a `Retry-After` header. If the agent keeps asking during that window, the seventh attempt triggers a ten-minute suspension. A second suspension within 24 hours sets a persistent block. D1 also limits each provider to ten new identities per rolling minute.

The recording script shows this policy on the staging career page. It makes an anonymous request, requests the browser challenge, then signs fresh reads and displays a role from the first admitted response. It stops at the first rate-limit response. [Recording script](scripts/record-demo.sh) · [D1 policy](src/policy.rs)
