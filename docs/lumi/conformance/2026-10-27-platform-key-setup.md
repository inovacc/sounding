# Lumi platform-key setup — as-built reading

Point-in-time reading against the Lumi platform requirements R-20.43 through R-20.49 in spec/20-platform.md (worktree B:/temp/lumi-key-setup), made 2026-10-27. This is a code and UI-source reading; the window has not been exercised here.

## Requirement reading

| Rule | Reading | Evidence |
|---|---|---|
| R-20.43 — setup appears when the platform key is absent and gives platform-origin instructions | READ: lumi_status gates a card inside the Lumi conversation. It names https://platform.inovacc.dev as selectable text and tells the person to use the platform's “AI services” / “Serviços de IA” and “Create service” / “Criar serviço” labels, enable “Chat” and “Knowledge” / “Conhecimento”, and copy the one-time secret. | ui/src/LumiChat.tsx; source labels: B:/inovacc-core/web/platform/i18n/en.json lines 165, 274, 284, 619, 682, 686 and pt-br.json lines 165, 274, 284, 619, 682, 686; platform flow: B:/inovacc-core/web/platform/README.md lines 49, 132–134 |
| R-20.44 — isolated masked field, not conversation input | READ: the setup is a form in the conversation region, separate from the message textarea; the key input has type=password and autocomplete=off. | ui/src/LumiChat.tsx |
| R-20.45 — submitted value is not retained or disclosed | READ: the uncontrolled input is cleared before invoking Tauri and again in finally; React state stores only the setup outcome. Rust wraps the validated value in a type whose Debug output is <redacted>; result/error messages do not include it. | ui/src/LumiChat.tsx; crates/app/src/lumi.rs |
| R-20.46 — verification avoids model execution, charge and platform mutation | PARTIAL / UNVERIFIED: the host makes one POST /v1/chat/completions with a bearer credential, X-Operation-Id, no model, and an empty messages array. Status mapping is unit-tested. Treating HTTP 400/402/422 as authenticated is an **unproven assumption** until tried once against the real platform with a real key. A 2xx response maps to unreachable and is never stored because it would mean the request was run. | crates/app/src/lumi.rs (setup_status_outcome, configure_platform_credential); docs/ISSUES.md I-12 |
| R-20.47 — rejected/unreachable outcomes stay retryable | READ: 401/403 return rejected; transport errors, 429, 5xx, 2xx and other statuses return unreachable; the card explains the outcome and leaves submission available again. Malformed values are rejected locally. | crates/app/src/lumi.rs; ui/src/LumiChat.tsx |
| R-20.48 — store only after accepted verification and return to chat | READ: only 400/402/422 attempt to write the same Windows Credential Manager entry read by credential() (sounding / ai.inovacc.dev). The UI re-reads lumi_status; when present it shows a short confirmation and enables the normal composer without restart. | crates/app/src/lumi.rs; crates/app/src/main.rs; ui/src/api.ts; ui/src/LumiChat.tsx |
| R-20.49 — platform key is separate from gate authorization | READ for this product: Sounding has no host lock credential, so there is no gate credential for the platform key to unlock or authorize. Q-20.9 therefore does not apply to this implementation. | apps/sounding/AGENTS.md; docs/ISSUES.md I-12 |

## Deviations and open evidence

- **Figma DEVIATION / NOT DESIGNED:** the requested light and dark frames (no key, verifying, rejected, unreachable, stored) were not created because the Figma connector returned UNAUTHORIZED / Reauthentication required on session creation. No frame IDs or screenshots exist for this reading.
- **Runtime UNVERIFIED:** the app window, live platform status behavior, keyring write/read cycle, retries and return to the composer have not been exercised.
- **Platform verification UNVERIFIED:** the 400/402/422 authentication inference has not been tried against the real platform with a real key. No real key was available or used.
- The cited platform README describes scope enforcement as a contract rather than current enforcement; choosing the requested chat and knowledge capabilities follows the platform's published setup instructions, but does not prove those scopes are enforced today.
