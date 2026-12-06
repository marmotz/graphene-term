# How to release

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