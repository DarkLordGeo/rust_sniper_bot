import { Shell } from "./components/Shell";
import { useHashRoute } from "./hooks/useHashRoute";
import { useLiveFeed } from "./hooks/useLiveFeed";
import { Launches } from "./pages/Launches";
import { Logs } from "./pages/Logs";
import { Overview } from "./pages/Overview";
import { Positions } from "./pages/Positions";
import { Settings } from "./pages/Settings";
import { TokenDetail } from "./pages/TokenDetail";
import { Trades } from "./pages/Trades";

export default function App() {
  const route = useHashRoute();
  const feed = useLiveFeed();
  return (
    <Shell route={route} feed={feed}>
      {route.page === "overview" && <Overview />}
      {route.page === "launches" && <Launches />}
      {route.page === "token" && <TokenDetail key={route.mint} mint={route.mint} />}
      {route.page === "positions" && <Positions />}
      {route.page === "trades" && <Trades />}
      {route.page === "settings" && <Settings />}
      {route.page === "logs" && <Logs />}
    </Shell>
  );
}
