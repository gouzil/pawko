#!/bin/bash
set -euo pipefail
# Reuse the sealed role runner and its original no-Java monitor on the new fixed archive.
sed 's/97cfe2a2947c93a910767a957eb8ef4e48e6aef1/d5cc545431f69ca4c81f09c9e17afa52d738f464/g; s/p034-interrupt[.]/p034-verify./g' \
  docs/evidence/p034-interrupt/repeat.sh | /bin/bash
