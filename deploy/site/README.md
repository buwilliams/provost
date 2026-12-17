# The public website on Fly.io

The website in `promo/site` is served at **https://provost.fly.dev** by the Fly app named `provost`. It is public: anyone with the address can open any page in it, with no sign-in. It is a separate app from Provost itself (`../README.md`), which sits behind its sign-in under another name.

- `Dockerfile`: Caddy 2.11.9 serving the site's files from `/srv` on port 8080, and nothing else.
- `fly.toml`: the app `provost`, region `iad`, one shared-CPU Machine with 256 MB, always running, https forced, a health check on `/` every 30 seconds. No volume and no secret.
- `deploy.sh`: copies `promo/site` to a scratch folder under `/tmp` and builds from that copy on Fly's builder, so only the site's files reach the image. It reads `promo/` and never writes to it. It refuses to deploy if the copy holds a hidden file, a link, or a file that is not `.html .css .js .svg .jpg .webp .mp4 .vtt`.

## Deploy after the site changes

```
fly auth whoami                 # the Fly login must be signed in
deploy/site/deploy.sh           # from the repository's root; about a minute
```

Everything in `promo/site` is published, including pictures and films that are not in Git (`promo/assets.txt`) and files no page links to. The script lists every file before it builds. A fresh checkout must download the assets first (`promo/README.md`), or the deploy would publish the site without them.

Then check:

```
fly status --app provost                                     # one Machine, started, 1 check passing
curl -sI https://provost.fly.dev/ | head -1                  # HTTP/2 200
fly ssh console --app provost -C "find /srv -type f"         # what is in the image
```

To go back: `fly releases --app provost`, then `fly deploy --app provost --config deploy/site/fly.toml --image <the earlier image>`.
