# 04: LLM Settings and Ask AI from the Bar

**What to build:** Settings gains the LLM section: endpoint URL, model name and API key configured once, stored in the OS credential store, with a Test button that sends one short greeting and reports success or the failure kind. Asking a question from the Bar sends it to the configured OpenAI-compatible endpoint and shows the answer in place with a Copy action.

**Blocked by:** 02: Bar query routing and calculator mode.

**Status:** ready-for-agent

- [ ] Saving Settings persists URL and model visibly and the API key only in the OS credential store (never in the settings file)
- [ ] Test reports success against a fake local endpoint and distinguishes unreachable-endpoint from rejected-key failures
- [ ] Asking from the Bar shows the fake endpoint's answer in the Bar and Copy puts it on the clipboard
- [ ] With no key configured, Ask AI shows a clear setup notice instead of failing silently
- [ ] No provider or model is bundled or required by default
