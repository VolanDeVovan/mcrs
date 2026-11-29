# Web client

`cargo playtest` starts the server. You build the page, and you start and stop the browser.

```bash
scripts/build-web.sh                       # writes target/bundle/mcrs.html
BACKEND=webgl2 scripts/build-web.sh        # writes target/bundle/mcrs-webgl2.html
cargo playtest start server --name web --idle 0 --wait
port=$(cargo playtest list | jq '.[] | select(.id == "web") | .port')
hash=$(grep -o 'certificate hash [0-9a-f]*' target/runs/web/log.txt | cut -d' ' -f3)
echo "file://$PWD/target/bundle/mcrs.html?server=https://127.0.0.1:$port&cert=$hash"
```

- Open the printed address in a browser process of your own with a scratch profile
  (`--user-data-dir=DIR --no-first-run`), as a background command. Never open it in the browser
  of the owner (`xdg-open`, `open -a`): it has private tabs.
- Without `?server=` and `&cert=` the page draws sky only. Other settings are query parameters
  in lower case, for example `&view=8`.
- The idle limit of the server counts `cargo playtest` commands, not the browser; so the block
  starts the server with `--idle 0`.
- There is no `shot` for a browser. Never capture the whole screen or a screen rectangle: the
  front window can be a private window of the owner. Capture only the window of your browser
  process. When you cannot, say that the page was not checked on screen, or ask the owner to
  look.
- At the end kill the browser process that you started, delete its scratch profile and run
  `cargo playtest stop web`.
