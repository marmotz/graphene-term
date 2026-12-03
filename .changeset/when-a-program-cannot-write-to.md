---
type: fix
---

When a program cannot write to the clipboard (OSC 52), or when the clipboard cannot be read for a paste, Graphene now writes a warning in its log instead of failing silently.
