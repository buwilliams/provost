# The public website, https://provost.fly.dev: Caddy serving the files of
# promo/site and nothing else. README.md beside this file has the commands.
#
# The build's context is a scratch copy of promo/site (deploy.sh makes it), so
# `COPY . /srv` brings in only the site's files. This Dockerfile stays outside
# that folder, so it is never served.

FROM caddy:2.11.9-alpine
COPY . /srv
EXPOSE 8080
CMD ["caddy", "file-server", "--root", "/srv", "--listen", ":8080"]
