# Provost website

The source for [provost.fly.dev](https://provost.fly.dev/) lives in `site/`. Photos, HUD examples and video are served separately from Git. To preview a fresh checkout, run these commands from the repository root. The download is about 45 MB.

```sh
cd promo/site
while read -r file; do
  curl -fsSL --create-dirs "https://provost.fly.dev/$file" -o "$file" || exit 1
done < ../assets.txt
python3 -m http.server 8080 --bind 127.0.0.1
```

Open [the preview](http://127.0.0.1:8080/) in Google Chrome. Keep the assets in place when deploying the site.
