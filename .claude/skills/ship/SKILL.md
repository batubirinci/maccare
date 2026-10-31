---
name: ship
description: Use when a MacCare change on a claude/* branch is finished and should land on main — "push et, PR aç, merge et", "bu dalı birleştir", "ship", "main'e al". Runs every gate, then push → PR → rebase-merge without asking, and verifies main carries the same content.
---

# MacCare: ship

Kullanıcı push / PR / merge için kalıcı izin verdi (2026-10-26). Kapılar yeşilse **sormadan** yap; "push edip merge edelim mi?" diye sorma.

## Ön koşullar

- İş, `origin/main`'den açılmış bir `claude/<ad>` dalında ve kendi worktree'sinde. Ana checkout'a doğrudan yazılmaz.
- git'i her zaman `/usr/bin/git` ile, düz komutlarla çağır (RTK worktree koruması `git …` ve `git -C …` biçimlerini reddeder).

## 1. Kapılar — hepsi yeşil olmalı

```bash
rtk cargo test
rtk cargo fmt --check
rtk cargo clippy --all-targets -- -D warnings
/usr/bin/git diff --check origin/main...HEAD
for f in ui/*.js; do node --check "$f" || exit 1; done
```

- Disk darsa `CARGO_INCREMENTAL=0` ile çalıştır.
- Yeni Tailwind sınıfı eklendiyse önce statik CSS'i yeniden derle (çevrimdışı v3.4.17 CLI; npx önbellek yolu değişmiş olabilir):
  `~/.npm/_npx/a040215083095e7d/node_modules/.bin/tailwindcss -c ui/tw.config.js -i ui/tw-input.css -o ui/assets/vendor/tailwind.css --minify`
- Bir kapı kırmızıysa **dur ve birleştirme**; kırmızı kapıyı ve çıktısını raporla.

## 2. Gönder

1. Commit: anlamlı mesaj, sonunda `Co-Authored-By` satırı.
2. `/usr/bin/git push -u origin HEAD`
3. `gh pr create` — gövde değişiklik özeti + kapı sonuçları (test sayısı) ve `🤖 Generated with [Claude Code](https://claude.com/claude-code)` ile biter.
4. `ccd_pr` `get_status`; PR görünmüyorsa `bind_pr`.
5. `gh pr merge --rebase` (dalı silme bayrağı **yok**).

## 3. Doğrula

```bash
/usr/bin/git fetch origin
/usr/bin/git diff --stat HEAD origin/main   # boş olmalı: rebase SHA'ları değiştirir, içerik aynı kalır
```

Rapor: PR linki, main'deki yeni uç SHA, kapı sonuçları.

## Hâlâ önce sorulacaklar

force-push · dal veya depo silme · başka depoya yazma · paketleme (`tauri build`) · `/Applications`'a kurulum.
