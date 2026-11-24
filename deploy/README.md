# Déploiement

Une seule machine Linux, avec Docker : Postgres, l'API et le front (Caddy) dans un
`docker compose`, et le HTTPS fourni par **Tailscale Funnel**. Pas de nom de domaine, pas de
redirection de ports sur la box : Funnel donne une adresse publique fixe
`https://<machine>.<tailnet>.ts.net` avec un certificat valide, indispensable pour installer la
PWA et faire vibrer les téléphones.

```
téléphones ──HTTPS──▶ Tailscale Funnel ──▶ 127.0.0.1:8088  web (Caddy) ─┬─ /api/*, /api/ws ─▶ api ─▶ postgres
                                                                          └─ le reste : front (PWA)
```

Tout passe par une seule origine : le cookie de rafraîchissement (`SameSite=Strict`) et le
WebSocket fonctionnent sans CORS. Ni l'API, ni Postgres, ni le Swagger ne sont exposés.

## Première installation

Prérequis : Docker (avec le plugin Compose) et Tailscale connecté au tailnet.

```bash
# Les deux dépôts côte à côte (sinon, régler FRONT_DIR dans .env)
git clone <BotC-back> && git clone <BotC-front>
cd BotC-back/deploy

cp .env.example .env
# Remplir POSTGRES_PASSWORD, JWT_SECRET et JWT_REFRESH_SECRET, chacun avec :
openssl rand -hex 32

# Adresse publique : le nom de la machine dans le tailnet
tailscale status --self --json | grep DNSName   # → PUBLIC_URL=https://<ce nom sans le point final>

docker compose up -d --build
docker compose ps        # postgres, api et web « healthy »
curl -s http://127.0.0.1:8088/api/health/ready

# Ouvre l'appli sur Internet (la première fois, Tailscale demande d'autoriser Funnel et HTTPS
# dans la console d'administration : suivre le lien affiché)
sudo tailscale funnel --bg 8088
tailscale funnel status
```

`--bg` garde Funnel actif après un redémarrage de la machine ; `restart: unless-stopped` fait de
même pour les conteneurs. Couper l'accès public : `sudo tailscale funnel --https=443 off`.

Les migrations de la base et les données de référence (scripts, rôles) s'appliquent seules au
démarrage de l'API.

## Mettre à jour

```bash
cd BotC-back && git pull && cd ../BotC-front && git pull && cd ../BotC-back/deploy
docker compose up -d --build
```

L'API s'arrête proprement (requêtes terminées, WebSockets fermés) ; les téléphones se reconnectent
seuls et rechargent l'état de la partie. Le front propose la nouvelle version sans l'imposer.

## Sauvegardes

```bash
./backup.sh                                     # → backups/botc-<date>.sql.gz (14 gardées)
crontab -e                                      # 0 4 * * * /chemin/BotC-back/deploy/backup.sh
```

Restaurer une sauvegarde (écrase la base) :

```bash
gunzip -c backups/botc-<date>.sql.gz | docker compose exec -T postgres psql -U botc -d botc
```

## Exploitation

```bash
docker compose logs -f api      # logs JSON de l'API (bornés à 30 Mo par service)
docker compose restart api
docker compose down             # arrête tout ; les données restent dans le volume pgdata
```

## Limites connues

- **Une seule instance de l'API** : les connexions temps réel vivent en mémoire.
- **Limite de débit par IP** pour la connexion (`RATE_LIMIT_AUTH_RPM`, 60/min) : toute une table
  derrière la même box partage ce quota. À relever dans `compose.yml` si besoin.
