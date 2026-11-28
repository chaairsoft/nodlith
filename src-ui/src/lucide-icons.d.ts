declare module "lucide-vue-next/dist/esm/icons/*" {
  import type { DefineComponent } from "vue";

  const Icon: DefineComponent<{
    size?: number | string;
    color?: string;
    strokeWidth?: number;
    absoluteStrokeWidth?: boolean;
    class?: string;
  }>;

  export default Icon;
}
