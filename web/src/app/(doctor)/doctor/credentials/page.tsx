import { getScreenSpec } from "@/lib/screen-registry";
import { ScreenPlaceholder } from "@/ui/ScreenPlaceholder";

export default function ScreenSCR040Page() {
  return <ScreenPlaceholder screen={getScreenSpec("SCR-040")} />;
}
