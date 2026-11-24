#!/usr/bin/env sh
# Sauvegarde de la base dans deploy/backups/, en gardant les 14 dernières.
# À lancer depuis n'importe où ; en cron, par exemple chaque nuit à 4 h :
#   0 4 * * * /chemin/vers/BotC-back/deploy/backup.sh
set -eu
cd "$(dirname "$0")"
mkdir -p backups
file="backups/botc-$(date +%Y-%m-%d-%H%M).sql.gz"
docker compose exec -T postgres pg_dump -U botc --clean --if-exists botc | gzip > "$file"
ls -1t backups/botc-*.sql.gz | tail -n +15 | xargs -r rm --
echo "Sauvegarde : $file"
