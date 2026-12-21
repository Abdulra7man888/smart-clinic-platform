import { getScreenSpec } from "@/lib/screen-registry";
import { ScreenPlaceholder } from "@/ui/ScreenPlaceholder";

export default function ScreenSCR060Page() {
  return <ScreenPlaceholder screen={getScreenSpec("SCR-060")} />;
}
