// The only place the frontend talks to Rust. Every call goes through a named,
// permission-checked Tauri command. There is no generic "run this" channel.

/** Normalizes anything thrown by invoke() into `{ code, message }`. */
export function normalizeError(error) {
  if (error && typeof error === "object" && typeof error.message === "string") {
    return {
      code: typeof error.code === "string" ? error.code : "unknown",
      message: error.message,
    };
  }
  if (typeof error === "string" && error.length > 0) {
    return { code: "unknown", message: error };
  }
  return { code: "unknown", message: "Something went wrong." };
}

function getInvoke(globalObject = globalThis) {
  return globalObject.__TAURI__?.core?.invoke ?? null;
}

/** Calls a Rust command. Rejects with a normalized `{ code, message }`. */
export async function call(command, args = {}, globalObject = globalThis) {
  const invoke = getInvoke(globalObject);
  if (!invoke) {
    throw { code: "unavailable", message: "fluxCare is not running inside its desktop shell." };
  }
  try {
    return await invoke(command, args);
  } catch (error) {
    throw normalizeError(error);
  }
}

export function getAppInfo() {
  return call("get_app_info");
}

/** Best effort: sends an error to the local log file. Never throws. */
export async function reportFrontendError(source, message) {
  try {
    await call("report_frontend_error", { source: String(source), message: String(message) });
  } catch {
    // Logging must never cause another error.
  }
}
