export interface ConnectionColorOption {
  value: string;
  label: string;
  swatchClass: string;
}

export const connectionColorOptions: ConnectionColorOption[] = [
  { value: "", label: "默认（无颜色）", swatchClass: "bg-transparent border-dashed" },
  { value: "#22c55e", label: "绿色", swatchClass: "bg-green-500" },
  { value: "#eab308", label: "黄色", swatchClass: "bg-yellow-500" },
  { value: "#f97316", label: "橙色", swatchClass: "bg-orange-500" },
  { value: "#ef4444", label: "红色", swatchClass: "bg-red-500" },
  { value: "#3b82f6", label: "蓝色", swatchClass: "bg-blue-500" },
  { value: "#a855f7", label: "紫色", swatchClass: "bg-purple-500" },
];
