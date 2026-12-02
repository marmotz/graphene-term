---
type: fix
---

The folder of the sockets and shell integration scripts is now refused when it is a symbolic link or belongs to another user, and one of yours that is too open is closed to other users instead of disabling the shell integration.
