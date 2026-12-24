# Privacy

retsurf has no telemetry, no accounts and no crash upload. The project runs no server that the
browser talks to. Browsing data stays on your device.

## Connections retsurf makes itself

Apart from the pages you open, and what those pages load, retsurf makes only these requests. Each
receiver sees your IP address and the retsurf version, sent as `User-Agent: retsurf/<version>`.

| Connection | Receiver | When | Turn it off |
| --- | --- | --- | --- |
| Update check | GitHub (`api.github.com`) | At startup, at most once a day; when you check by hand | **Settings > System > Updates > Auto-check on startup** |
| Update download | GitHub | When you choose to install an update, on PortMaster and Linux | Only happens when you ask |
| Filter lists | `easylist.to`, or the servers of the lists you set in `config.toml` | At startup, when the lists are missing or older than **Update every (days)**; when you turn the ad blocker on in that state | **Settings > Content > Ad blocker > Enabled**; **Update every (days)** at 0 stops the refresh |

Searches go to the search engine you pick, DuckDuckGo Lite by default. Files you download come
from the site that offers them.

## What is stored on your device

In the user data directory (see [Configuration](docs/CONFIGURATION.md)):

| Data | Notes |
| --- | --- |
| History | Up to **Max entries** pages; **Settings > Content > History > Record history** stops it |
| Cookies and site storage | Kept across restarts; **Settings > Browser > Keep site data** off keeps them only until you quit |
| Open tabs | Reopened at the next start; **Settings > Browser > Restore tabs** |
| Bookmarks, with the time each was last opened | Until you remove them |
| Download list | Until you clear it |
| Site icons | For bookmarked, visited and open sites |
| Settings, bindings, themes, caches | |
| Logs | The current run and the one before |

retsurf does not encrypt this data: anyone who can read the device or its SD card can read it.
On Android, the system backup and the transfer to a new phone leave it out.

**Settings > System > Clear browsing data** removes history, cookies, site storage, the cache, the
saved session, the open tabs and the list of finished downloads. Bookmarks, settings, logs and the
downloaded files stay. IndexedDB is not cleared yet; delete `servo/client-storage-v1/` in the data
directory by hand while retsurf is closed.

## Logs

retsurf never sends logs by itself. They can contain addresses of pages and downloads, more of them
at the `debug` level, so read a log before you attach it to a public issue.

## What pages can see

- The ad blocker blocks requests that match EasyList and EasyPrivacy. It does not stop every tracker.
- **Clean links** removes known tracking parameters from page addresses.
- There is no private browsing mode, and no protection against fingerprinting.
- All sites run in one process, with no site isolation.

Report security problems as described in [SECURITY.md](SECURITY.md).
