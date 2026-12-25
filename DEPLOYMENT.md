# GitHub tests and automatic deployment

`.github/workflows/deploy.yml` runs on pull requests and on pushes to `main`. It checks
frontend lint, tests and build, operator-script tests, Rust/Postgres tests, both bots,
the production Docker image, and the LinkBridge build. A pull request only runs the
checks; nothing is deployed from it. Tests use a disposable
GitHub-hosted runner and its own database, never the Ubuntu production database.
Only a successful run deploys its exact commit over SSH and checks
`https://oasisaero.ru/`. Manual runs deploy only when run against `main`.

### Release at a chosen time

A line in the message of the commit pushed to `main` holds the tested release until then,
at most 5.5 hours ahead:

```text
Deploy-At: 2026-12-26T03:00+03:00
```

Cancel the run on GitHub to call it off; run the workflow by hand on `main` to release at
once. Later pushes wait in the queue behind it.

## Prepare Ubuntu once

Use a normal SSH user that owns the production Git checkout (for example,
`ubuntu`, with the project at `/home/ubuntu/minecraft`). Install Docker Engine,
Compose, Buildx, Git, curl, OpenSSL, and util-linux (`flock`). The checkout must
have an `origin` remote and a local `main` branch. Start the stack manually first;
configure its `.env.docker`, public DNS, SMTP, and Minecraft directory ownership.

The deployment user needs Docker access without an interactive sudo prompt:

```sh
sudo usermod -aG docker ubuntu
```

If earlier setup commands used sudo, ensure this user owns the checkout and build
caches. For the example username and path:

```sh
sudo chown -R ubuntu:ubuntu /home/ubuntu/minecraft
sudo chown -R 1000:1000 /home/ubuntu/minecraft/mc/velocity /home/ubuntu/minecraft/mc/purpur
```

Log out and reconnect. As that user, **without sudo**, verify access and log in:

```sh
docker ps
docker login dhi.io --username YOUR_DOCKER_USERNAME
git -C /home/ubuntu/minecraft fetch origin main
```

Paste your Docker read token at the password prompt. A previous `sudo docker
login` saved credentials for root; the deployment user needs its own login.
Docker-group access grants control equivalent to root: give it only to a trusted
deployment account. For a private repository, configure that user's Git access
with a read-only GitHub deploy key so `git fetch` never asks for credentials.

## Configure SSH and GitHub

1. On your own computer, generate a dedicated Actions login key with
   `ssh-keygen -t ed25519 -f ~/.ssh/oasis-actions -C oasis-actions`. Leave its
   passphrase empty for unattended use; do not overwrite an existing key.
2. Add the contents of `~/.ssh/oasis-actions.pub` to the Ubuntu deployment user's
   `~/.ssh/authorized_keys`. Its `.ssh` directory must have mode 700 and
   `authorized_keys` mode 600. Keep your existing login keys.
3. Obtain the server host key through your existing trusted SSH connection or
   hosting console: `cat /etc/ssh/ssh_host_ed25519_key.pub`. This is a public key,
   different from the Actions login key.
4. In GitHub repository **Settings → Secrets and variables → Actions**, add:

| Secret | Value |
| --- | --- |
| `DHI_USERNAME` | Docker Hub username |
| `DHI_TOKEN` | Docker personal access token with Read permission |
| `DEPLOY_HOST` | Ubuntu public IP address or hostname |
| `DEPLOY_USER` | Deployment username, e.g. `ubuntu` |
| `SSH_PRIVATE_KEY` | Entire private `oasis-actions` key, including BEGIN/END lines |
| `SSH_KNOWN_HOSTS` | `SERVER_IP ssh-ed25519 AAAA...` using the server host key |

The known-hosts entry must use exactly the host in `DEPLOY_HOST`. For a custom SSH
port use `[SERVER_IP]:PORT ssh-ed25519 AAAA...`. Verify the host key via a trusted
connection rather than blindly trusting a new network scan.

Add these repository **Variables** on the same settings page:

| Variable | Value |
| --- | --- |
| `DEPLOY_PATH` | Absolute project path, e.g. `/home/ubuntu/minecraft`, without spaces |
| `DEPLOY_PORT` | Optional SSH port; defaults to `22` |

Create an environment named `production` under **Settings → Environments**, and
restrict its deployment branch to `main`. Required reviewers are optional; leave
them unset for fully automatic deployment. Restrict pushes to `main` to trusted
maintainers because pushed code can control the production server. Keep the
Resend key and production database secrets only in the server's `.env.docker`.

## Deploy

Commit and push the workflow, `scripts/deploy.sh`, and documentation to `main`.
Follow **Actions → Test and deploy**. The deployment updates a clean server
checkout with `git merge --ff-only`; it refuses local tracked changes or a
checkout ahead of the tested revision. An untracked file that the tested commit
starts tracking is moved to `.git/deploy-untracked-<timestamp>/` before the
merge, so a stale local copy can neither block a deployment nor be overwritten.
Do not edit tracked files directly on the server. Both builds complete before running services are changed. The workflow
does not copy its test environment file to production.

A deployment restarts Purpur and Velocity, which disconnects players briefly, only when
`plugin/`, `proxy-plugin/`, `mc-config/` or `scripts/build-plugin.sh` changed since the game last started
(its commit is in `.git/oasis-game-commit`), or when Compose recreates it for a changed
`compose.yaml` or variable. A website or bot release leaves players online. To force a
restart on the next deployment, write anything invalid into that file.
Worlds, AuthMe data, secrets, and Docker volumes persist. Schema migrations run
when the app starts. The pipeline does not make backups or automatically roll
back database migrations; keep operational backups using `scripts/export.sh`.
The final HTTPS check verifies the website responds, not authenticated gameplay,
mailbox delivery, or every API operation.

If a run fails, inspect its Actions logs. Fix the failure and push another commit,
or rerun the current commit. Do not rerun an older deployment after a newer commit
has already been installed; the deployment script intentionally rejects it.

## Require passing checks before a merge

GitHub runs the checks on every pull request, but only branch protection makes them
mandatory. In the repository open **Settings → Branches → Add branch protection rule**:

1. Branch name pattern: `main`.
2. Turn on **Require a pull request before merging**. With a single maintainer set the
   required approvals to 0.
3. Turn on **Require status checks to pass before merging** and select
   `frontend-and-scripts`, `plugin`, `bots (bot)`, `bots (tg-bot)`, `backend` and
   `docker-image`. A check appears in the search after its first run.
4. Turn on **Do not allow bypassing the above settings**.

## One-time server tasks

These change the server or DNS, so they are done by hand.

### 1. Install the new backup script

The timer runs an installed copy, which a deployment does not replace. Check the free
space first: the history is now longer (local: 14 daily and 4 weekly worlds, 30 daily
and 12 weekly databases; Google Drive: 7 daily and 2 weekly worlds, the same databases).

```sh
df -h /mnt/hdd250_back-1
rclone about gdrive:
sudo install -m 755 /home/cyclicoff/minecraft/scripts/auto-backup.sh /usr/local/bin/oasis-backup.sh
```

If space is short, set smaller values in `/etc/oasis-backup.env`, for example
`WORLD_KEEP_DAILY=7`, `WORLD_KEEP_WEEKLY=2`, `GDRIVE_WORLD_KEEP_DAILY=3`. Install the
script after the panel with migration `0066` is deployed; before that a successful
result cannot be recorded, and a failure goes straight to Telegram.

Every run writes `backup_ok` (or `backup_offsite_ok`) or `backup_failed` to the admin
log. If the database cannot take the entry, a failure is sent to `TELEGRAM_OWNER_IDS`
directly. Once one `backup_ok` exists, the panel raises `backup_missing` when none
follows for five hours.

### 2. Docker log limits

`compose.yaml` caps each service at 5 files of 20 MB. Docker applies this only to new
containers, so the first deployment recreates every service it starts, the database
and the Velocity proxy included; players are disconnected once. Containers of other
projects on the host keep their own settings.

### 3. A separate login for `discovod`

Its deploy key is in the `authorized_keys` of `cyclicoff`, a member of the `docker`
group. That is full control of the server. Do **not** add the new user to the `docker`
group: it would bring the same rights back. Rootless Docker gives the project its own
engine instead. These steps have not been tried on the server; plan a quiet hour.

```sh
sudo apt-get install -y uidmap dbus-user-session docker-ce-rootless-extras slirp4netns systemd-container
sudo adduser --disabled-password --gecos "" discovod
sudo loginctl enable-linger discovod
sudo machinectl shell discovod@ /usr/bin/dockerd-rootless-setuptool.sh install
sudo install -d -m 700 -o discovod -g discovod /home/discovod/.ssh
```

1. Back up its database and volumes, stop the project under `cyclicoff`, and move its
   folder and data to `/home/discovod`. Volumes of the old engine are not visible in
   the rootless one.
2. Move only the discovod key line from `/home/cyclicoff/.ssh/authorized_keys` to
   `/home/discovod/.ssh/authorized_keys` (owner `discovod`, mode 600). Put
   `restrict,pty ` in front of the key. Keep your own session open while you do this.
3. In its GitHub secrets change the deploy user to `discovod` and the path to the new
   folder, then run its deployment.
4. Rootless containers cannot use ports below 1024 by default and do not share a Docker
   network with the Minecraft stack. If a proxy container reaches discovod by container
   name, publish a port and point the proxy at the host instead.
5. Check: `sudo -u discovod docker -H unix:///var/run/docker.sock ps` must answer
   "permission denied", and logging in as `cyclicoff` with the discovod key must fail.

### 4. DNS at reg.ru

- **TTL:** the `A` record of `oasisaero.ru` lives 24 hours. Set the zone's TTL to 5-10
  minutes. After a move to another address players then wait minutes, not a day. Do it
  at least a day before you need it: the old value stays in caches for its full time.
- **iCloud DKIM:** the record `sig1._domainkey` is missing, so mail sent from iCloud can
  land in spam. Open the custom email domain settings on iCloud.com, choose
  `oasisaero.ru` and copy the DKIM record exactly as shown there; it is normally a
  `CNAME`. In the reg.ru form enter only `sig1._domainkey` as the subdomain. Do not
  replace the records of the panel's own mail provider: one domain may have several
  DKIM records, but only one SPF record.

Check both afterwards:

```sh
dig +noall +answer oasisaero.ru A
dig +short sig1._domainkey.oasisaero.ru CNAME
```
