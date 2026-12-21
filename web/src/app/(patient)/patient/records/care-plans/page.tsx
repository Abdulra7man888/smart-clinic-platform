import { getScreenSpec } from "@/lib/screen-registry";
import { ScreenPlaceholder } from "@/ui/ScreenPlaceholder";

export default function ScreenSCR021Page() {
  return <ScreenPlaceholder screen={getScreenSpec("SCR-021")} />;
}
