---
type: fix
---

Security: a program sharing the user account can no longer crash Graphene with a crafted JSON message on the multiplexing socket, which used to bypass the parser's nesting limit until the stack overflowed. The JSON parser is updated to serde_json 1.0.157, closing the advisories RUSTSEC-2026-0649 and RUSTSEC-2026-0650.
