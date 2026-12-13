# Provost website

The source for [provost.fly.dev](https://provost.fly.dev/) lives in `site/`. Photos, HUD examples and video are served separately from Git. To preview a fresh checkout, run these commands from the repository root. This downloads missing assets from the live site and keeps local edits.

```sh
cd promo/site
while read -r file; do
  test -s "$file" && continue
  curl -fsSL --create-dirs "https://provost.fly.dev/$file" -o "$file" || exit 1
done < ../assets.txt
npx serve -l tcp://127.0.0.1:8080
```

Open [the film](http://127.0.0.1:8080/#film) in Google Chrome. The server supports seeking. Check that *One More Lap* runs for 1:12 and the English captions match. Until a new cut goes live, a fresh download gets the previous film.

Deploy `site/` with the matching film (`assets/provost-get-your-life-back.mp4`), poster (`assets/img/film-poster.jpg`) and captions (`one-more-lap.vtt`) together. The local editing archive in `production/one-more-lap.zip` stays outside the site and Git.
