import { useEffect, useState } from "react";

export type Route =
  | { page: "overview" } | { page: "launches" } | { page: "token"; mint: string } | { page: "positions" }
  | { page: "trades" } | { page: "settings" } | { page: "logs" };

export function parseHash(hash: string): Route {
  const [, page = "", param] = hash.replace(/^#/, "").split("/");
  switch (page) {
    case "launches": case "positions": case "trades": case "settings": case "logs": return { page };
    case "token": return param ? { page: "token", mint: decodeURIComponent(param) } : { page: "launches" };
    default: return { page: "overview" };
  }
}

export function useHashRoute(): Route {
  const [route, setRoute] = useState(() => parseHash(location.hash));
  useEffect(() => {
    const on = () => setRoute(parseHash(location.hash));
    window.addEventListener("hashchange", on);
    return () => window.removeEventListener("hashchange", on);
  }, []);
  return route;
}
