# How to release

## Prerequisites

`changeset.mjs release` first captures the screenshots of the site and the README
(`scripts/screenshots.mjs`), before it changes any file. It needs:

- Linux with an X11 session;
- `xdotool` and ImageMagick (`import`).

Do not touch the keyboard nor the mouse during the capture. If it fails, nothing is
released. Check the images of `site/src/assets/screenshots/` by eye before
committing. On a machine
without an X11 session, `./scripts/changeset.mjs release --no-screenshots` keeps the
current images.

## Prepare code

```
git switch develop && git pull
git switch main && git pull
git merge develop
./scripts/changeset.mjs release
git add . && git commit -m "Bump to vx.x.x"
git tag vx.x.x
git push && git push --tags
git switch develop
git merge main
git push
```

## Launch the release

https://github.com/marmotz/graphene-term/actions/workflows/release.yml