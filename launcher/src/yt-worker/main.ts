import { BotGuardClient, parseChallengeData } from "bgutils-js/botguard";
import { WebPoMinter } from "bgutils-js/webpo";
import { buildURL, GOOG_API_KEY } from "bgutils-js/utils";
import { Platform, Player } from "youtubei.js/web";

const USER_AGENT =
  "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
const REQUEST_KEY = "O43z0dpjhgX20SCx4KAo";

Platform.shim.eval = async (data, env) => {
  const props: string[] = [];
  if (env.n) props.push(`n: exportedVars.nFunction(${JSON.stringify(env.n)})`);
  if (env.sig) props.push(`sig: exportedVars.sigFunction(${JSON.stringify(env.sig)})`);
  return new Function(`${data.output}\nreturn { ${props.join(", ")} }`)();
};

const fetchProxied: typeof fetch = async (input, init) => {
  const rawUrl =
    typeof input === "string"
      ? input
      : input instanceof URL
      ? input.toString()
      : input.url;
  if (
    rawUrl.startsWith("https://www.youtube.com/") ||
    rawUrl.startsWith("https://jnn-pa.googleapis.com/")
  ) {
    const proxied = `${window.location.origin}/yt-worker/proxy?url=${encodeURIComponent(rawUrl)}`;
    return fetch(proxied, init);
  }
  return fetch(input, init);
};

interface CachedMinter {
  minter: WebPoMinter;
  expiresAtMs: number;
}

let playerPromise: Promise<Player> | null = null;
let minterState: CachedMinter | null = null;
let minterInitPromise: Promise<WebPoMinter | null> | null = null;
const potCache = new Map<string, { pot: string; expiresAtMs: number }>();

async function getPlayer(): Promise<Player | null> {
  if (!playerPromise) {
    playerPromise = Player.create(undefined, fetchProxied).catch((e) => {
      playerPromise = null;
      throw e;
    });
  }
  try {
    return await playerPromise;
  } catch {
    return null;
  }
}

async function getMinter(): Promise<WebPoMinter | null> {
  const now = Date.now();
  if (minterState && now < minterState.expiresAtMs) {
    return minterState.minter;
  }
  if (!minterInitPromise) {
    minterInitPromise = (async () => {
      try {
        const crRes = await fetchProxied(buildURL("Create", true), {
          method: "POST",
          headers: {
            "User-Agent": USER_AGENT,
            Accept: "application/json",
            "Content-Type": "application/json+protobuf",
            "x-goog-api-key": GOOG_API_KEY,
            "x-user-agent": "grpc-web-javascript/0.1",
          },
          body: JSON.stringify([REQUEST_KEY]),
        });
        if (!crRes.ok) return null;
        const rawChallenge = await crRes.json();
        const parsed = parseChallengeData(rawChallenge);
        const interp =
          parsed?.interpreterJavascript?.privateDoNotAccessOrElseSafeScriptWrappedValue;
        if (interp) {
          new Function(interp)();
        }
        const bg = await BotGuardClient.create({
          globalName: parsed.globalName,
          globalObject: window as unknown as Record<string, unknown>,
          program: parsed.program,
        });
        const webPoSignalOutput: Parameters<typeof bg.snapshot>[0]["webPoSignalOutput"] = [];
        const bgResponse = await bg.snapshot({ webPoSignalOutput });
        const itRes = await fetchProxied(buildURL("GenerateIT", true), {
          method: "POST",
          headers: {
            "User-Agent": USER_AGENT,
            Accept: "application/json",
            "Content-Type": "application/json+protobuf",
            "x-goog-api-key": GOOG_API_KEY,
            "x-user-agent": "grpc-web-javascript/0.1",
          },
          body: JSON.stringify([REQUEST_KEY, bgResponse]),
        });
        if (!itRes.ok) return null;
        const itData = await itRes.json();
        const ttlSecs = Number(itData?.[1] || 3600);
        const minter = await WebPoMinter.create(
          { integrityToken: itData[0], estimatedTtlSecs: ttlSecs },
          webPoSignalOutput as never
        );
        minterState = {
          minter,
          expiresAtMs: Date.now() + Math.max(300, ttlSecs - 300) * 1000,
        };
        return minter;
      } catch {
        return null;
      } finally {
        minterInitPromise = null;
      }
    })();
  }
  return minterInitPromise;
}

async function mintCachedPot(binding?: string | null): Promise<string | null> {
  if (!binding) return null;
  const cached = potCache.get(binding);
  if (cached && Date.now() < cached.expiresAtMs) {
    return cached.pot;
  }
  const minter = await getMinter();
  if (!minter) return null;
  try {
    const pot = await minter.mintAsWebsafeString(binding);
    potCache.set(binding, { pot, expiresAtMs: Date.now() + 20 * 60 * 1000 });
    return pot;
  } catch {
    return null;
  }
}

interface WorkerRequest {
  id: string;
  action: "prep" | "decipher" | "warmup";
  video_id?: string;
  visitor_data?: string | null;
  inputs?: Array<{ url?: string | null; signature_cipher?: string | null }>;
}

async function handleRequest(req: WorkerRequest) {
  if (req.action === "warmup") {
    await Promise.allSettled([getPlayer(), getMinter()]);
    return { ready: true };
  }
  if (req.action === "prep") {
    const [player, sessionPot, streamPot] = await Promise.all([
      getPlayer(),
      mintCachedPot(req.visitor_data ?? null),
      mintCachedPot(req.video_id ?? null),
    ]);
    return {
      signature_timestamp: player?.signature_timestamp || null,
      session_pot: sessionPot,
      stream_pot: streamPot,
    };
  }
  if (req.action === "decipher") {
    const player = await getPlayer();
    const inputs = req.inputs ?? [];
    if (!player) {
      return { urls: inputs.map((x) => x.url ?? "") };
    }
    const nsigCache = new Map<string, string>();
    const urls: string[] = [];
    for (const inp of inputs) {
      try {
        const solved = await player.decipher(
          inp.url ?? undefined,
          inp.signature_cipher ?? undefined,
          undefined,
          nsigCache
        );
        urls.push(solved);
      } catch {
        urls.push(inp.url ?? "");
      }
    }
    return { urls };
  }
  return null;
}

window.addEventListener("message", async (ev: MessageEvent) => {
  const data = ev.data as WorkerRequest | undefined;
  if (!data || !data.id || !data.action) return;
  let result: unknown = null;
  try {
    result = await handleRequest(data);
  } catch {
    result = null;
  }
  window.parent.postMessage(
    {
      __sonora_yt_worker_res: true,
      id: data.id,
      result,
    },
    "*"
  );
});

// Pre-warm silently in background shortly after idle load
setTimeout(() => {
  void getPlayer();
  void getMinter();
}, 150);
