---
type: fix
---

Kitty images: when the file or shared memory of an image cannot be used, programs always get the same error, as the protocol requires, so it no longer describes local files. A path replaced by a symbolic link while the image is loading is refused.
