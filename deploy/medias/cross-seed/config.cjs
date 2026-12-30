const { execFileSync } = require("node:child_process");

const { QBIT_USER, QBIT_PASSWORD, PROWLARR_API_KEY, REGIE_PROWLARR_URL: PROWLARR, REGIE_QBITTORRENT_URL } = process.env;

const qbittorrent = new URL(REGIE_QBITTORRENT_URL);
qbittorrent.username = encodeURIComponent(QBIT_USER);
qbittorrent.password = encodeURIComponent(QBIT_PASSWORD);

let indexers;
try {
  indexers = JSON.parse(
    execFileSync(
      "wget",
      ["-qO-", "-T", "30", `--header=X-Api-Key: ${PROWLARR_API_KEY}`, `${PROWLARR}/api/v1/indexer`],
      { stdio: ["ignore", "pipe", "ignore"] },
    ),
  );
} catch {
  throw new Error(`Prowlarr injoignable sur ${PROWLARR}`);
}

module.exports = {
  torznab: indexers
    .filter(({ enable, protocol }) => enable && protocol === "torrent")
    .map(({ id }) => `${PROWLARR}/${id}/api?apikey=${PROWLARR_API_KEY}`),
  torrentClients: [`qbittorrent:${qbittorrent.href}`],
  useClientTorrents: true,
  action: "inject",
  matchMode: "strict",
  linkDirs: [],
  skipRecheck: false,
  autoResumeMaxDownload: 0,
  delay: 60,
  searchCadence: "1 day",
  rssCadence: "30 minutes",
  excludeRecentSearch: "3 days",
  excludeOlder: "2 weeks",
  searchLimit: 100,
};
