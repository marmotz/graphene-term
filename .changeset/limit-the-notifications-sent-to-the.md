---
type: fix
---

Limit the notifications sent to the desktop: a program that loops on notifications or on the bell no longer floods it. Each pane can send 5 notifications in a row, then one per second, and the latest one is never lost while the pane stays open and unseen. The count on the window's icon and the requests for attention follow the same limit. Change it in the Notifications section of the settings tab, or with `burst_count` and `per_second` in `[notifications.rate_limit]`; `per_second = 0` turns it off.
