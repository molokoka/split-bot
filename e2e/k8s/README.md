# Deploying to Scaleway Kubernetes (Kapsule)

Walkthrough for standing up the bot on a fresh Scaleway account: create the
cluster and registry, build and push the image, then apply the manifests in
this directory.

Prerequisites: [`scw` CLI](https://github.com/scaleway/scaleway-cli) logged
in (`scw init`), `kubectl`, and `docker`.

## 1. Create the Kubernetes cluster

```bash
scw k8s cluster create name=split version=1.32.7 \
  pools.0.name=default pools.0.node-type=DEV1-M pools.0.size=1

scw k8s kubeconfig install <cluster-id>
```

Wait for the cluster to reach `ready` status (`scw k8s cluster get
<cluster-id>`) before continuing.

## 2. Create the container registry

```bash
scw registry namespace create name=split
```

Note the namespace's endpoint from the output (e.g. `rg.fr-par.scw.cloud/split`).

Log Docker in to it:

```bash
docker login rg.fr-par.scw.cloud/split -u nologin --password-stdin <<< "$SCW_SECRET_KEY"
```

## 3. Build and push the image

The image compiles the Cargo workspace itself (a `rust:1.96-bookworm` build stage, then a
distroless runtime), so there is nothing to build on the host first:

Tag it with the commit's short SHA, never `latest`: the manifest pins that exact tag,
so applying it can't roll the bot back to an older image.

```bash
TAG=$(git rev-parse --short HEAD)
docker build -t rg.fr-par.scw.cloud/split/split-telegram-bot:$TAG .
docker push rg.fr-par.scw.cloud/split/split-telegram-bot:$TAG
```

Then set the `image:` field in `e2e/k8s/base/deployment.yaml` to that tag. If your
registry namespace or region differs from `split` / `fr-par`, adjust it there too.

## 4. Create the namespace and secret

```bash
kubectl apply -f e2e/k8s/base/namespace.yaml

kubectl create secret generic split-telegram \
  --namespace split \
  --from-literal=TELEGRAM_BOT_TOKEN="<token from BotFather>"
```

## 5. Apply the storage and deployment

```bash
kubectl apply -f e2e/k8s/base/pvc.yaml
kubectl apply -f e2e/k8s/base/deployment.yaml
```

Check it came up:

```bash
kubectl -n split get pods
kubectl -n split logs -f deployment/split-telegram-bot
```

You should see `Bot started, polling for updates...` in the logs.

## Redeploying after a code change

Build and push the commit's image, pin its tag in the manifest, commit that, then apply:

```bash
TAG=$(git rev-parse --short HEAD)
docker build -t rg.fr-par.scw.cloud/split/split-telegram-bot:$TAG .
docker push rg.fr-par.scw.cloud/split/split-telegram-bot:$TAG
sed -i '' "s|split-telegram-bot:.*$|split-telegram-bot:$TAG|" e2e/k8s/base/deployment.yaml
kubectl apply -f e2e/k8s/base/deployment.yaml
```

The manifest then always names the image that's running. Don't use `kubectl set image`
on its own: the next `apply` would put the manifest's older tag back.

The `Recreate` strategy in `e2e/k8s/base/deployment.yaml` is required, not incidental:
the bot long-polls Telegram for updates, and two replicas polling at once
would race for the same updates. Never scale this deployment beyond 1
replica or switch it to `RollingUpdate`.

## Other useful commands

The runtime image is distroless, so it has no shell. To inspect the SQLite
file or the environment, attach a throwaway debug container that shares the
bot's process namespace — no SSH or security-group changes needed (the
database is at `/proc/1/root/data/split.db` from inside it):

```bash
POD=$(kubectl -n split get pod -l app=split-telegram-bot -o name | head -1)
kubectl -n split debug -it "$POD" --image=busybox --target=split-telegram-bot -- sh
```

Measure the bot's resident memory, for sizing `resources` in
`e2e/k8s/base/deployment.yaml`:

```bash
POD=$(kubectl -n split get pod -l app=split-telegram-bot -o name | head -1)
kubectl -n split debug -it "$POD" --image=busybox --target=split-telegram-bot -- grep VmRSS /proc/1/status
```

Stop the bot without losing data (scales to 0 — the Deployment, Secret,
and PVC all stay in place, so it's a one-liner to bring back):

```bash
kubectl -n split scale deployment/split-telegram-bot --replicas=0
```

Resume it:

```bash
kubectl -n split scale deployment/split-telegram-bot --replicas=1
```
