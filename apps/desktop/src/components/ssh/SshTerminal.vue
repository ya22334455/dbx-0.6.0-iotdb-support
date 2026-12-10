<script setup lang="ts">
import { computed, nextTick, onActivated, onBeforeUnmount, onDeactivated, onMounted, ref, watch } from "vue";
import {
  Activity,
  BookmarkPlus,
  Check,
  ClipboardCopy,
  Command,
  Container,
  Copy,
  Cpu,
  Download,
  Eraser,
  FileDown,
  FolderSync,
  Columns2,
  Loader2,
  Minus,
  MoreHorizontal,
  Network,
  Palette,
  PanelRightClose,
  PanelRightOpen,
  Pause,
  Play,
  PlugZap,
  Plus,
  Radio,
  RefreshCw,
  RotateCcw,
  Search,
  Server,
  Square,
  Star,
  TerminalSquare,
  Target,
  Trash2,
  Upload,
  X,
} from "@lucide/vue";
import { Splitpanes, Pane } from "splitpanes";
import "splitpanes/dist/splitpanes.css";
import { Button } from "@/components/ui/button";
import { useSplitPaneSizes } from "@/composables/useSplitPaneSizes";
import { useTheme } from "@/composables/useTheme";
import { safeLocalStorageGet, safeLocalStorageSet } from "@/lib/safeStorage";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { Input } from "@/components/ui/input";
import { SearchableSelect } from "@/components/ui/searchable-select";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { useConnectionStore } from "@/stores/connectionStore";
import { useSettingsStore } from "@/stores/settingsStore";
import { useSshWorkspaceStore, type SshTerminalTabStatus } from "@/stores/sshWorkspaceStore";
import * as api from "@/lib/api";
import {
  listSshCommandOptionalConditions,
  renderSshCommandTemplate,
  sshCommandOptionalConditionKey,
  sshCommandTemplateError,
  visibleSshCommandTemplateSegments,
  type SshCommandParameter,
  type SshCommandTemplate,
} from "@/lib/sshCommandTemplate";
import {
  encodeSshFavoriteCommand,
  exportSshFavoriteCommands,
  groupSshFavoriteCommands,
  importSshFavoriteCommands,
  listSshFavoriteCommands,
  type SshFavoriteCommand,
} from "@/lib/sshFavoriteCommand";
import { formatSshCliCommand } from "@/lib/sshCli";
import { loadRecentList, rememberRecentItem, saveRecentList, stepHistoryIndex } from "@/lib/sshRecentList";
import {
  loadSavedSshTunnels,
  removeSavedSshTunnel,
  saveSshTunnelList,
  upsertSavedSshTunnel,
  type SavedSshTunnel,
} from "@/lib/sshSavedTunnels";
import { stripAnsi } from "@/lib/sshTerminalSearch";
import { extractTerminalCwd, formatHostUptime } from "@/lib/sshTerminalCwd";
import {
  SSH_TERMINAL_THEME_OPTIONS,
  formatSessionDuration,
  normalizeSshCursorStyle,
  normalizeSshRightClickMode,
  normalizeSshTerminalThemeId,
  resolveSshTerminalTheme,
  type SshCursorStyle,
  type SshRightClickMode,
  type SshTerminalThemeId,
} from "@/lib/sshTerminalThemes";
import { copyToClipboard } from "@/lib/clipboard";
import { isTauriRuntime } from "@/lib/tauriRuntime";
import { useToast } from "@/composables/useToast";
import type { SshHostInspection, SshHostStats, SshLocalForwardInfo, SshTunnelProbeResult } from "@/lib/tauri";
import type { QueryTab } from "@/types/database";
import SftpBrowser from "./SftpBrowser.vue";
import SshDockerPanel from "./SshDockerPanel.vue";
import SshQuickCommandPalette, { type SshPaletteTemplateItem } from "./SshQuickCommandPalette.vue";
import SshXtermView from "./SshXtermView.vue";

const props = defineProps<{
  connectionId: string;
  sftpPathTarget?: QueryTab["sftpPathTarget"];
}>();

type CommandTemplateGroup = {
  label: string;
  commands: SshCommandTemplate[];
};

type CommandTemplateOption = {
  id: string;
  label: string;
  template: SshCommandTemplate;
};

type TunnelPreset = {
  label: string;
  localPort: string;
  remotePort: string;
};

type TunnelProbeView = SshTunnelProbeResult & {
  checked_at_ms: number;
};

const connectionStore = useConnectionStore();
const settingsStore = useSettingsStore();
const sshWorkspaceStore = useSshWorkspaceStore();
const { toast } = useToast();
const { isDark } = useTheme();

const showFiles = ref(true);
const showTunnels = ref(false);
const {
  sizes: sshWorkspaceSizes,
  onResized: onSshWorkspaceResized,
  reset: resetSshWorkspaceSizes,
} = useSplitPaneSizes("dbx-split:ssh-workspace", [64, 36]);
// Command/quick bars default collapsed so the terminal owns more vertical space.
const showQuickBar = ref(safeLocalStorageGet("dbx-ssh-show-quick") === "1");
const showCommandBar = ref(safeLocalStorageGet("dbx-ssh-show-cmd") === "1");
const showDockerPanel = ref(safeLocalStorageGet("dbx-ssh-show-docker") === "1");
const showHostStats = ref(safeLocalStorageGet("dbx-ssh-show-stats") === "1");
const copyOnSelect = ref(safeLocalStorageGet("dbx-ssh-copy-on-select") === "1");
const fontSizeDelta = ref(Number.parseInt(safeLocalStorageGet("dbx-ssh-font-delta") || "0", 10) || 0);
const terminalThemeId = ref<SshTerminalThemeId>(normalizeSshTerminalThemeId(safeLocalStorageGet("dbx-ssh-theme")));
const cursorStyle = ref<SshCursorStyle>(normalizeSshCursorStyle(safeLocalStorageGet("dbx-ssh-cursor-style")));
const cursorBlink = ref<boolean>(safeLocalStorageGet("dbx-ssh-cursor-blink") !== "0");
const rightClickMode = ref<SshRightClickMode>(normalizeSshRightClickMode(safeLocalStorageGet("dbx-ssh-right-click")));
const logHighlight = ref<boolean>(safeLocalStorageGet("dbx-ssh-log-highlight") === "1");
const autoReconnect = ref<boolean>(safeLocalStorageGet("dbx-ssh-auto-reconnect") === "1");
const commandPaletteOpen = ref(false);

const hostStats = ref<SshHostStats | null>(null);
const hostStatsLoading = ref(false);
const hostStatsPaused = ref(false);
const hostStatsError = ref("");
const showHostInspection = ref(false);
const hostInspectionTab = ref<"processes" | "ports">("processes");
const hostInspection = ref<SshHostInspection | null>(null);
const hostInspectionLoading = ref(false);
const hostInspectionError = ref("");

const renamingTabId = ref<string | null>(null);
const renamingTabTitle = ref("");
const tabMenuOpen = ref(false);
const tabMenuTabId = ref<string | null>(null);
const tabMenuX = ref(0);
const tabMenuY = ref(0);
const paneDimsByTabId = ref<Record<string, { cols: number; rows: number }>>({});
const autoReconnectCountdownByTabId = ref<Record<string, number>>({});
const autoReconnectAttemptsByTabId = new Map<string, number>();
const autoReconnectTimers = new Map<string, number>();
const previousTabStatusById = new Map<string, SshTerminalTabStatus>();
const AUTO_RECONNECT_MAX_ATTEMPTS = 5;
const AUTO_RECONNECT_DELAY_SECS = 3;
const terminalCwdByTabId = ref<Record<string, string>>({});
const syncedSftpTarget = ref<QueryTab["sftpPathTarget"]>(undefined);
const syncedSftpAt = ref(0);
const propSftpAt = ref(0);
watch(
  () => props.sftpPathTarget?.requestId,
  () => {
    if (props.sftpPathTarget) propSftpAt.value = Date.now();
  },
  { immediate: true },
);
const effectiveSftpPathTarget = computed(() => {
  const propTarget = props.sftpPathTarget;
  const localTarget = syncedSftpTarget.value;
  if (!propTarget) return localTarget;
  if (!localTarget) return propTarget;
  return syncedSftpAt.value >= propSftpAt.value ? localTarget : propTarget;
});
const tunnelLocalHost = ref("127.0.0.1");
const tunnelLocalPort = ref("");
const tunnelRemoteHost = ref("127.0.0.1");
const tunnelRemotePort = ref("");
const tunnelError = ref("");
const tunnelStarting = ref(false);
const tunnelLoading = ref(false);
const stoppingTunnelId = ref("");
const tunnels = ref<SshLocalForwardInfo[]>([]);
const lastStartedTunnelId = ref("");
const copiedTunnelId = ref("");
const tunnelNowMs = ref(Date.now());
const recentTunnelPresets = ref<TunnelPreset[]>(loadRecentTunnelPresets());
const savedTunnels = ref<SavedSshTunnel[]>(loadSavedSshTunnels(props.connectionId));
const tunnelAlias = ref("");
const startingAllSavedTunnels = ref(false);
const commandInput = ref("");
const favoriteCommandInput = ref("");
const favoriteGroupInput = ref("");
const favoriteLabelInput = ref("");
const selectedCommandId = ref("");
const commandParameterValues = ref<Record<string, string>>({});
const enabledOptionalConditionKeys = ref<Set<string>>(new Set());
const probingTunnelId = ref("");
const formProbe = ref<TunnelProbeView | null>(null);
const probeByTunnelId = ref<Record<string, TunnelProbeView>>({});
const terminalUiError = ref("");
const favoriteImportInput = ref<HTMLInputElement | null>(null);
const commandHistory = ref<string[]>([]);
const historyIndex = ref(-1);
const historyDraft = ref("");
const broadcastInput = ref(false);
const splitOn = ref(false);
const splitTabId = ref<string | null>(null);
const focusedPane = ref<"primary" | "split">("primary");
const primaryPane = ref<{
  focus: () => void;
  openFind: () => void;
  closeFind: () => void;
  copyText: () => Promise<void>;
  fit: () => void;
  isFindOpen: () => boolean;
  cols: () => number;
  rows: () => number;
} | null>(null);
const splitPane = ref<typeof primaryPane.value>(null);

let tunnelClockTimer: number | undefined;
let copiedTunnelTimer: number | undefined;
let hostStatsTimer: number | undefined;
let hostStatsSessionToken = 0;
let windowResizeHandler: (() => void) | null = null;
let visibilityHandler: (() => void) | null = null;

const RECENT_TUNNEL_KEY = "dbx-ssh-recent-tunnels";
const RECENT_TUNNEL_LIMIT = 6;

function loadRecentTunnelPresets(): TunnelPreset[] {
  const raw = safeLocalStorageGet(RECENT_TUNNEL_KEY);
  if (!raw) return [];
  try {
    const parsed = JSON.parse(raw) as unknown;
    if (!Array.isArray(parsed)) return [];
    return parsed
      .map((item) => {
        if (!item || typeof item !== "object") return null;
        const row = item as { label?: unknown; localPort?: unknown; remotePort?: unknown };
        const remotePort = String(row.remotePort ?? "").trim();
        const localPort = String(row.localPort ?? "").trim();
        if (!remotePort) return null;
        return {
          label: String(row.label ?? `:${remotePort}`).trim() || `:${remotePort}`,
          localPort,
          remotePort,
        } satisfies TunnelPreset;
      })
      .filter((item): item is TunnelPreset => !!item)
      .slice(0, RECENT_TUNNEL_LIMIT);
  } catch {
    return [];
  }
}

function rememberRecentTunnel(localPort: number, remotePort: number) {
  const next: TunnelPreset = {
    label: `:${remotePort}`,
    localPort: localPort > 0 ? String(localPort) : "",
    remotePort: String(remotePort),
  };
  const rest = recentTunnelPresets.value.filter(
    (item) => !(item.remotePort === next.remotePort && item.localPort === next.localPort),
  );
  recentTunnelPresets.value = [next, ...rest].slice(0, RECENT_TUNNEL_LIMIT);
  safeLocalStorageSet(RECENT_TUNNEL_KEY, JSON.stringify(recentTunnelPresets.value));
}

const commandTemplates: SshCommandTemplate[] = [
  { label: "top", command: "top" },
  { label: "df -h", command: "df -h" },
  { label: "free -h", command: "free -h" },
  { label: "docker ps", command: "docker ps" },
];

const portParameter: SshCommandParameter = {
  key: "port",
  label: "端口",
  kind: "port",
  placeholder: "1-65535",
};
const protocolParameter: SshCommandParameter = {
  key: "protocol",
  label: "协议",
  kind: "select",
  options: [
    { label: "TCP", value: "tcp" },
    { label: "UDP", value: "udp" },
  ],
};
const serviceParameter: SshCommandParameter = {
  key: "service",
  label: "服务",
  kind: "service",
  placeholder: "nginx.service",
};
const lineCountParameter: SshCommandParameter = {
  key: "lines",
  label: "行数",
  kind: "integer",
  placeholder: "行数",
  min: 1,
};
const entryTypeParameter: SshCommandParameter = {
  key: "entry_type",
  label: "类型",
  kind: "select",
  options: [
    { label: "文件", value: "f" },
    { label: "目录", value: "d" },
  ],
};
const sourceParameter: SshCommandParameter = {
  key: "source",
  label: "来源 IPv4/CIDR",
  kind: "ipv4",
  placeholder: "192.168.1.0/24",
};
const containerParameter: SshCommandParameter = {
  key: "container",
  label: "容器",
  kind: "text",
  placeholder: "容器名称或 ID",
};
const followParameter: SshCommandParameter = {
  key: "follow",
  label: "实时跟踪",
  kind: "select",
  optional: true,
  prefix: " ",
  options: [{ label: "实时跟踪", value: "-f" }],
};
const commandTemplateGroups: CommandTemplateGroup[] = [
  {
    label: "系统与资源",
    commands: [
      { label: "系统概况", command: "uptime && uname -a && cat /etc/os-release && free -h && df -hT" },
      {
        label: "目录占用",
        command: "du -h --max-depth={depth} {path} 2>/dev/null | sort -h",
        parameters: [
          { key: "depth", label: "目录深度", kind: "integer", placeholder: "深度", min: 1 },
          { key: "path", label: "路径", kind: "text", placeholder: "/var" },
        ],
      },
      { label: "块设备", command: "lsblk -o NAME,SIZE,FSTYPE,TYPE,MOUNTPOINT" },
      {
        label: "资源采样",
        command: "vmstat {interval} {count}",
        parameters: [
          { key: "interval", label: "间隔秒数", kind: "integer", placeholder: "秒", min: 1 },
          { key: "count", label: "采样次数", kind: "integer", placeholder: "次数", min: 1 },
        ],
      },
    ],
  },
  {
    label: "文件查找",
    commands: [
      {
        label: "查找文件",
        command: "find {path}",
        parameters: [
          { key: "path", label: "路径", kind: "text", placeholder: "/var/log" },
          { ...entryTypeParameter, optional: true, prefix: " -type " },
          { key: "name", label: "名称", kind: "text", placeholder: "*.log", optional: true, prefix: " -name " },
          {
            key: "comparison",
            label: "大小关系",
            kind: "select",
            optional: true,
            group: "size",
            prefix: " -size ",
            options: [
              { label: "大于", value: "+" },
              { label: "小于", value: "-" },
            ],
          },
          { key: "size", label: "大小", kind: "integer", placeholder: "大小", min: 1, optional: true, group: "size" },
          {
            key: "size_unit",
            label: "单位",
            kind: "select",
            optional: true,
            group: "size",
            options: [
              { label: "字节", value: "c" },
              { label: "KB", value: "k" },
              { label: "MB", value: "M" },
              { label: "GB", value: "G" },
            ],
          },
          {
            key: "time_direction",
            label: "时间范围",
            kind: "select",
            optional: true,
            group: "mtime",
            prefix: " -mtime ",
            options: [
              { label: "最近 N 天", value: "-" },
              { label: "早于 N 天", value: "+" },
            ],
          },
          { key: "days", label: "天数", kind: "integer", placeholder: "天数", min: 1, optional: true, group: "mtime" },
        ],
      },
      {
        label: "搜索文件内容",
        command: "grep -In{recursive} -- {keyword} {path}",
        parameters: [
          {
            key: "recursive",
            label: "递归",
            kind: "select",
            optional: true,
            options: [{ label: "递归目录", value: "R" }],
          },
          { key: "keyword", label: "关键字", kind: "text", placeholder: "关键字" },
          { key: "path", label: "文件或目录", kind: "text", placeholder: "/var/log" },
        ],
      },
    ],
  },
  {
    label: "网络与端口",
    commands: [
      {
        label: "查看端口",
        command: "ss -lntup",
        parameters: [{ ...portParameter, optional: true, prefix: " | grep :" }],
      },
      {
        label: "查看占用文件",
        command: "sudo lsof",
        parameters: [
          { ...portParameter, optional: true, prefix: " -i :" },
          {
            key: "process_id",
            label: "进程 PID",
            kind: "integer",
            placeholder: "PID",
            min: 1,
            optional: true,
            prefix: " -p ",
          },
          { key: "file", label: "文件或目录", kind: "text", placeholder: "/var/log", optional: true, prefix: " -- " },
        ],
      },
      { label: "网络概况", command: "ip -brief addr && ip route && ss -s" },
      {
        label: "主机连通",
        command: "ping -c {count} {host}",
        parameters: [
          { key: "count", label: "次数", kind: "integer", placeholder: "次数", min: 1 },
          { key: "host", label: "目标主机", kind: "text", placeholder: "example.com" },
        ],
      },
      {
        label: "端口探测",
        command: "nc -vz {host} {port}",
        parameters: [{ key: "host", label: "目标主机", kind: "text", placeholder: "example.com" }, portParameter],
      },
      {
        label: "HTTP 响应头",
        command: "curl -I {url}",
        parameters: [{ key: "url", label: "URL", kind: "text", placeholder: "https://example.com" }],
      },
      {
        label: "DNS 查询",
        command: "dig {domain}",
        parameters: [
          { key: "domain", label: "域名", kind: "text", placeholder: "example.com" },
          {
            key: "record_type",
            label: "记录类型",
            kind: "select",
            optional: true,
            prefix: " ",
            options: [
              { label: "A", value: "A" },
              { label: "AAAA", value: "AAAA" },
              { label: "CNAME", value: "CNAME" },
              { label: "MX", value: "MX" },
              { label: "TXT", value: "TXT" },
            ],
          },
          {
            key: "dns_server",
            label: "DNS 服务器",
            kind: "text",
            placeholder: "8.8.8.8",
            optional: true,
            prefix: " @",
          },
        ],
      },
      {
        label: "路由追踪",
        command: "traceroute {host}",
        parameters: [{ key: "host", label: "目标主机", kind: "text", placeholder: "example.com" }],
      },
      {
        label: "TLS 证书",
        command:
          'host={host}; openssl s_client -connect "$host":{port} -servername "$host" </dev/null 2>/dev/null | openssl x509 -noout -subject -issuer -dates',
        parameters: [{ key: "host", label: "目标主机", kind: "text", placeholder: "example.com" }, portParameter],
      },
      {
        label: "端口抓包",
        command: "sudo tcpdump -nn",
        parameters: [
          {
            key: "interface",
            label: "网卡",
            kind: "text",
            placeholder: "eth0",
            optional: true,
            prefix: " -i ",
          },
          { key: "count", label: "包数量", kind: "integer", placeholder: "数量", min: 1, prefix: " -c " },
          { ...portParameter, prefix: " port " },
        ],
      },
    ],
  },
  {
    label: "进程与服务",
    commands: [
      {
        label: "查看进程",
        command: "ps aux",
        parameters: [
          {
            key: "sort",
            label: "排序",
            kind: "select",
            optional: true,
            prefix: " --sort=-",
            options: [
              { label: "CPU", value: "%cpu" },
              { label: "内存", value: "%mem" },
              { label: "运行时间", value: "etime" },
            ],
          },
          { key: "keyword", label: "关键字", kind: "text", placeholder: "java", optional: true, prefix: " | grep -- " },
        ],
      },
      {
        label: "服务管理",
        command: "sudo systemctl {action} {service}",
        parameters: [
          {
            key: "action",
            label: "动作",
            kind: "select",
            options: [
              { label: "查看状态", value: "status" },
              { label: "启动", value: "start" },
              { label: "停止", value: "stop" },
              { label: "重启", value: "restart" },
              { label: "开机启用", value: "enable" },
              { label: "开机禁用", value: "disable" },
            ],
          },
          serviceParameter,
        ],
      },
    ],
  },
  {
    label: "日志",
    commands: [
      {
        label: "Journal 日志",
        command: "journalctl",
        parameters: [
          { ...serviceParameter, optional: true, prefix: " -u " },
          {
            key: "priority",
            label: "级别",
            kind: "select",
            optional: true,
            prefix: " -p ",
            options: [
              { label: "紧急", value: "emerg" },
              { label: "警报", value: "alert" },
              { label: "严重", value: "crit" },
              { label: "错误", value: "err" },
              { label: "警告", value: "warning" },
            ],
          },
          { ...lineCountParameter, optional: true, prefix: " -n " },
          {
            key: "journal_mode",
            label: "输出方式",
            kind: "select",
            optional: true,
            prefix: " ",
            options: [
              { label: "不分页", value: "--no-pager" },
              { label: "实时跟踪", value: "-f" },
            ],
          },
        ],
      },
      {
        label: "文件日志",
        command: "tail",
        parameters: [
          { ...lineCountParameter, optional: true, prefix: " -n " },
          followParameter,
          { key: "file", label: "文件", kind: "text", placeholder: "/var/log/app.log", prefix: " " },
        ],
      },
      {
        label: "内核日志",
        command: "dmesg -T",
        parameters: [
          {
            key: "level",
            label: "级别",
            kind: "select",
            optional: true,
            prefix: " --level=",
            options: [
              { label: "错误", value: "err" },
              { label: "警告", value: "warn" },
              { label: "信息", value: "info" },
            ],
          },
          {
            key: "keyword",
            label: "关键字",
            kind: "text",
            placeholder: "oom",
            optional: true,
            prefix: " | grep -i -- ",
          },
        ],
      },
    ],
  },
  {
    label: "Docker",
    commands: [
      { label: "容器列表", command: "docker ps --format 'table {{.Names}}\t{{.Status}}\t{{.Ports}}'" },
      {
        label: "容器管理",
        command: "docker {action} {container}",
        parameters: [
          {
            key: "action",
            label: "动作",
            kind: "select",
            options: [
              { label: "检查", value: "inspect" },
              { label: "启动", value: "start" },
              { label: "停止", value: "stop" },
              { label: "重启", value: "restart" },
            ],
          },
          containerParameter,
        ],
      },
      {
        label: "容器日志",
        command: "docker logs",
        parameters: [
          { ...lineCountParameter, optional: true, prefix: " --tail " },
          followParameter,
          { ...containerParameter, prefix: " " },
        ],
      },
      {
        label: "进入容器",
        command: "docker exec -it {container} {shell}",
        parameters: [
          containerParameter,
          {
            key: "shell",
            label: "Shell",
            kind: "select",
            options: [
              { label: "bash", value: "/bin/bash" },
              { label: "sh", value: "/bin/sh" },
            ],
          },
        ],
      },
    ],
  },
  {
    label: "UFW 防火墙",
    commands: [
      {
        label: "防火墙控制",
        command: "sudo ufw {action}",
        parameters: [
          {
            key: "action",
            label: "动作",
            kind: "select",
            options: [
              { label: "查看状态", value: "status verbose" },
              { label: "启用", value: "enable" },
              { label: "停用", value: "disable" },
            ],
          },
        ],
      },
      {
        label: "端口规则",
        command: "sudo ufw {action}{source} to any port {port} proto {protocol}",
        parameters: [
          {
            key: "action",
            label: "动作",
            kind: "select",
            options: [
              { label: "放行", value: "allow" },
              { label: "撤销放行", value: "delete allow" },
            ],
          },
          { ...sourceParameter, optional: true, prefix: " from " },
          portParameter,
          protocolParameter,
        ],
      },
    ],
  },
  {
    label: "Firewalld 防火墙",
    commands: [
      {
        label: "防火墙控制",
        command: "{command}",
        parameters: [
          {
            key: "command",
            label: "动作",
            kind: "select",
            options: [
              { label: "查看状态", value: "sudo firewall-cmd --state && sudo firewall-cmd --list-all" },
              { label: "启动", value: "sudo systemctl start firewalld" },
              { label: "停止", value: "sudo systemctl stop firewalld" },
              { label: "重启", value: "sudo systemctl restart firewalld" },
              { label: "开机启用", value: "sudo systemctl enable firewalld" },
              { label: "开机禁用", value: "sudo systemctl disable firewalld" },
              { label: "重载规则", value: "sudo firewall-cmd --reload" },
            ],
          },
        ],
      },
      {
        label: "端口规则",
        command:
          'sudo firewall-cmd --permanent {action}=\'rule family="ipv4"{source} port port="{port}" protocol="{protocol}" accept\' && sudo firewall-cmd --reload',
        parameters: [
          {
            key: "action",
            label: "动作",
            kind: "select",
            options: [
              { label: "放行", value: "--add-rich-rule" },
              { label: "移除", value: "--remove-rich-rule" },
            ],
          },
          { ...sourceParameter, optional: true, prefix: ' source address="', suffix: '"' },
          portParameter,
          protocolParameter,
        ],
      },
    ],
  },
];

const commandTemplateOptions: CommandTemplateOption[] = commandTemplateGroups.flatMap((group, groupIndex) =>
  group.commands.map((template, commandIndex) => ({
    id: `${groupIndex}:${commandIndex}`,
    label: `${group.label} / ${template.label}`,
    template,
  })),
);
const commandTemplateIds = ["", ...commandTemplateOptions.map((option) => option.id)];

const tunnelPresets: TunnelPreset[] = [
  { label: "MySQL", localPort: "13306", remotePort: "3306" },
  { label: "Postgres", localPort: "15432", remotePort: "5432" },
  { label: "Redis", localPort: "16379", remotePort: "6379" },
  { label: "Mongo", localPort: "27018", remotePort: "27017" },
  { label: "IoTDB", localPort: "16667", remotePort: "6667" },
];

const connection = computed(() => connectionStore.getConfig(props.connectionId));
const workspace = computed(() => sshWorkspaceStore.workspaces[props.connectionId] ?? null);
const tabs = computed(() => workspace.value?.tabs ?? []);
const activeTab = computed(() => {
  const currentWorkspace = workspace.value;
  if (!currentWorkspace?.activeTabId) return null;
  return currentWorkspace.tabs.find((tab) => tab.id === currentWorkspace.activeTabId) ?? null;
});
const status = computed(() => activeTab.value?.status ?? "disconnected");
const endpoint = computed(() => activeTab.value?.endpoint ?? "");
const errorText = computed(() => activeTab.value?.error || terminalUiError.value);
const canDisconnect = computed(() => !!activeTab.value?.sessionId && status.value !== "disconnected");
const sshCliCommand = computed(() => formatSshCliCommand(connection.value));
const connectedTabCount = computed(
  () => tabs.value.filter((tab) => tab.status === "connected" && tab.sessionId).length,
);
const splitTab = computed(() => tabs.value.find((tab) => tab.id === splitTabId.value) ?? null);
const splitTabChoices = computed(() => tabs.value.filter((tab) => tab.id !== activeTab.value?.id));
const terminalFontSize = computed(() => {
  const base = Number(settingsStore.editorSettings.fontSize);
  const safeBase = Number.isFinite(base) ? base : 13;
  return Math.min(28, Math.max(10, Math.round(safeBase + fontSizeDelta.value)));
});

function adjustTerminalFontSize(delta: number) {
  if (delta === 0) {
    fontSizeDelta.value = 0;
  } else {
    const base = Number(settingsStore.editorSettings.fontSize);
    const safeBase = Number.isFinite(base) ? base : 13;
    const nextSize = Math.min(28, Math.max(10, Math.round(safeBase + fontSizeDelta.value + delta)));
    fontSizeDelta.value = nextSize - Math.round(safeBase);
  }
  safeLocalStorageSet("dbx-ssh-font-delta", String(fontSizeDelta.value));
  toast(`终端字号: ${terminalFontSize.value}px`, 1200);
}

function toggleCopyOnSelect() {
  copyOnSelect.value = !copyOnSelect.value;
  safeLocalStorageSet("dbx-ssh-copy-on-select", copyOnSelect.value ? "1" : "0");
  toast(copyOnSelect.value ? "已开启选中即复制" : "已关闭选中即复制", 1400);
}

function setTerminalTheme(id: SshTerminalThemeId) {
  terminalThemeId.value = id;
  safeLocalStorageSet("dbx-ssh-theme", id);
}

function setCursorStyle(style: SshCursorStyle) {
  cursorStyle.value = style;
  safeLocalStorageSet("dbx-ssh-cursor-style", style);
}

function toggleCursorBlink() {
  cursorBlink.value = !cursorBlink.value;
  safeLocalStorageSet("dbx-ssh-cursor-blink", cursorBlink.value ? "1" : "0");
}

function setRightClickMode(mode: SshRightClickMode) {
  rightClickMode.value = mode;
  safeLocalStorageSet("dbx-ssh-right-click", mode);
  toast(mode === "xshell" ? "右键模式: Xshell 直接复制/粘贴" : "右键模式: 完整终端菜单", 1800);
}

function toggleLogHighlight() {
  logHighlight.value = !logHighlight.value;
  safeLocalStorageSet("dbx-ssh-log-highlight", logHighlight.value ? "1" : "0");
  toast(logHighlight.value ? "已开启日志关键词高亮 (ERROR/WARN/INFO/IP)" : "已关闭日志关键词高亮", 1800);
}

function toggleAutoReconnect() {
  autoReconnect.value = !autoReconnect.value;
  safeLocalStorageSet("dbx-ssh-auto-reconnect", autoReconnect.value ? "1" : "0");
  if (!autoReconnect.value) {
    cancelAllAutoReconnects();
  }
  toast(autoReconnect.value ? "已开启断线自动重连（仅异常断线触发）" : "已关闭断线自动重连", 1800);
}

const jumpHopCount = computed(
  () => (connection.value?.transport_layers ?? []).filter((layer) => layer.enabled !== false && layer.type === "ssh").length,
);

const activeThemePreset = computed(() => resolveSshTerminalTheme(terminalThemeId.value, isDark.value));

const activeThemeLabel = computed(() =>
  terminalThemeId.value === "auto"
    ? `自动 (${activeThemePreset.value.label})`
    : activeThemePreset.value.label,
);

const paletteTemplates: SshPaletteTemplateItem[] = commandTemplateGroups.flatMap((group, groupIndex) =>
  group.commands.map((template, commandIndex) => ({
    id: `${groupIndex}:${commandIndex}`,
    group: group.label,
    label: template.label,
    command: template.command,
    parameterized: Boolean(template.parameters?.length),
  })),
);

function cancelAutoReconnectForTab(tabId?: string | null) {
  if (!tabId) return;
  const timer = autoReconnectTimers.get(tabId);
  if (timer != null) {
    window.clearInterval(timer);
    autoReconnectTimers.delete(tabId);
  }
  if (tabId in autoReconnectCountdownByTabId.value) {
    const next = { ...autoReconnectCountdownByTabId.value };
    delete next[tabId];
    autoReconnectCountdownByTabId.value = next;
  }
}

function cancelAllAutoReconnects() {
  for (const timer of autoReconnectTimers.values()) {
    window.clearInterval(timer);
  }
  autoReconnectTimers.clear();
  autoReconnectCountdownByTabId.value = {};
}

function scheduleAutoReconnect(tabId: string) {
  if (!autoReconnect.value) return;
  if (autoReconnectTimers.has(tabId)) return;
  const attempts = autoReconnectAttemptsByTabId.get(tabId) ?? 0;
  if (attempts >= AUTO_RECONNECT_MAX_ATTEMPTS) {
    toast(`自动重连已达上限（${AUTO_RECONNECT_MAX_ATTEMPTS} 次），请手动重连`, 2600);
    return;
  }
  autoReconnectAttemptsByTabId.set(tabId, attempts + 1);
  let remaining = AUTO_RECONNECT_DELAY_SECS;
  autoReconnectCountdownByTabId.value = { ...autoReconnectCountdownByTabId.value, [tabId]: remaining };
  const timer = window.setInterval(() => {
    remaining -= 1;
    if (remaining <= 0) {
      cancelAutoReconnectForTab(tabId);
      const tab = tabs.value.find((item) => item.id === tabId);
      if (tab && autoReconnect.value && !tab.manualDisconnect && tab.status !== "connected" && tab.status !== "connecting") {
        void reconnectTab(tabId).catch(() => {});
      }
      return;
    }
    autoReconnectCountdownByTabId.value = { ...autoReconnectCountdownByTabId.value, [tabId]: remaining };
  }, 1000);
  autoReconnectTimers.set(tabId, timer);
}

function startRenameTab(tabId: string, currentTitle: string) {
  tabMenuOpen.value = false;
  renamingTabId.value = tabId;
  renamingTabTitle.value = currentTitle;
}

function commitRenameTab() {
  const tabId = renamingTabId.value;
  const nextTitle = renamingTabTitle.value.trim();
  renamingTabId.value = null;
  if (tabId && nextTitle) {
    sshWorkspaceStore.renameTab(tabId, nextTitle);
  }
}

function cancelRenameTab() {
  renamingTabId.value = null;
  renamingTabTitle.value = "";
}

function openTabContextMenu(event: MouseEvent, tabId: string) {
  event.preventDefault();
  tabMenuTabId.value = tabId;
  tabMenuX.value = Math.min(event.clientX, window.innerWidth - 168);
  tabMenuY.value = Math.min(event.clientY, window.innerHeight - 180);
  tabMenuOpen.value = true;
}

function closeTabContextMenu() {
  tabMenuOpen.value = false;
}

async function closeOtherShellTabs(keepTabId: string) {
  tabMenuOpen.value = false;
  for (const tab of tabs.value) {
    if (tab.id !== keepTabId) cancelAutoReconnectForTab(tab.id);
  }
  if (splitTabId.value && splitTabId.value !== keepTabId) {
    splitTabId.value = null;
    splitOn.value = false;
    focusedPane.value = "primary";
  }
  await sshWorkspaceStore.closeOtherTabs(props.connectionId, keepTabId);
  await nextTick();
  fitPanes();
}

async function refreshHostInspection() {
  hostInspectionLoading.value = true;
  hostInspectionError.value = "";
  try {
    hostInspection.value = await api.sshHostInspection(props.connectionId);
  } catch (error) {
    hostInspectionError.value = error instanceof Error ? error.message : String(error);
  } finally {
    hostInspectionLoading.value = false;
  }
}

function openHostInspection(tab?: "processes" | "ports") {
  if (tab) {
    if (showHostInspection.value && hostInspectionTab.value === tab) {
      showHostInspection.value = false;
      void nextTick(fitPanes);
      return;
    }
    hostInspectionTab.value = tab;
    showHostInspection.value = true;
  } else {
    showHostInspection.value = !showHostInspection.value;
  }
  if (showHostInspection.value) {
    void refreshHostInspection();
  }
  void nextTick(fitPanes);
}

function hostProgressBarColor(percent: number | null | undefined, warnAt = 75, dangerAt = 90) {
  if (percent == null) return "bg-muted-foreground/40";
  if (percent >= dangerAt) return "bg-destructive";
  if (percent >= warnAt) return "bg-amber-500";
  return "bg-emerald-500";
}

function handlePaletteRunCommand(command: string) {
  submitTerminalCommand(command);
}

function handlePaletteSelectTemplate(id: string) {
  if (!showCommandBar.value) {
    showCommandBar.value = true;
    safeLocalStorageSet("dbx-ssh-show-cmd", "1");
  }
  selectCommandTemplate(id);
  void nextTick(fitPanes);
}
const terminalFontFamily = computed(() => {
  const family = String(settingsStore.editorSettings.fontFamily || "").trim();
  return family || 'ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, "Liberation Mono", "Courier New", monospace';
});
const focusedTab = computed(() =>
  focusedPane.value === "split" && splitOn.value ? splitTab.value : activeTab.value,
);
const focusedXterm = computed(() =>
  focusedPane.value === "split" && splitOn.value ? splitPane.value : primaryPane.value,
);
const focusedSessionDuration = computed(() => formatSessionDuration(focusedTab.value?.connectedAtMs, tunnelNowMs.value));
const focusedDimensionsLabel = computed(() => {
  const tabId = focusedTab.value?.id;
  const dims = tabId ? paneDimsByTabId.value[tabId] : null;
  if (dims) return `${dims.cols} × ${dims.rows}`;
  const fallback = paneSize();
  return `${fallback.cols} × ${fallback.rows}`;
});
const rawFavoriteCommands = computed(
  () => settingsStore.desktopSettings.ssh_command_favorites[props.connectionId] ?? [],
);
const favoriteCommands = computed(() => listSshFavoriteCommands(rawFavoriteCommands.value));
const favoriteCommandGroups = computed(() => groupSshFavoriteCommands(favoriteCommands.value));
const selectedCommandTemplate = computed(
  () => commandTemplateOptions.find((option) => option.id === selectedCommandId.value)?.template ?? null,
);
const selectedCommandIsParameterized = computed(() => !!selectedCommandTemplate.value?.parameters?.length);
const selectedCommandOptionalConditions = computed(() => {
  const template = selectedCommandTemplate.value;
  return template ? listSshCommandOptionalConditions(template) : [];
});
const availableOptionalConditions = computed(() =>
  selectedCommandOptionalConditions.value.filter((condition) => !enabledOptionalConditionKeys.value.has(condition.key)),
);
const selectedCommandError = computed(() => {
  const template = selectedCommandTemplate.value;
  return template
    ? sshCommandTemplateError(template, commandParameterValues.value, enabledOptionalConditionKeys.value)
    : null;
});
const selectedCommandSegments = computed(() => {
  const template = selectedCommandTemplate.value;
  return template ? visibleSshCommandTemplateSegments(template, enabledOptionalConditionKeys.value) : [];
});

const tunnelTarget = computed(() => {
  const config = connection.value;
  if (!config) return null;
  if (config.db_type === "ssh") {
    return { host: "127.0.0.1", port: "" };
  }
  return {
    host: config.host || "127.0.0.1",
    port: config.port > 0 ? String(config.port) : "",
  };
});

const statusText = computed(() => {
  if (status.value === "connecting") return "Connecting";
  if (status.value === "connected") return "Connected";
  if (status.value === "error") return "Error";
  return "Disconnected";
});

function paneSize() {
  const pane = focusedXterm.value ?? primaryPane.value;
  return { cols: pane?.cols() || 100, rows: pane?.rows() || 30 };
}

function fitPanes() {
  primaryPane.value?.fit();
  splitPane.value?.fit();
}

function focusActivePane() {
  focusedXterm.value?.focus();
}

async function ensureInitialTab() {
  await sshWorkspaceStore.init();
  const config = connection.value;
  if (!config) return;
  const size = paneSize();
  await sshWorkspaceStore.ensureInitialTab(props.connectionId, config, size.cols, size.rows, "xterm-256color");
  await nextTick();
  fitPanes();
  focusActivePane();
}

function handleTerminalCommandError(error: unknown) {
  terminalUiError.value = error instanceof Error ? error.message : String(error);
}

async function openNewTab() {
  const config = connection.value;
  if (!config) {
    terminalUiError.value = "Connection config not found";
    return;
  }
  terminalUiError.value = "";
  const size = paneSize();
  await sshWorkspaceStore.openTab(props.connectionId, config, size.cols, size.rows);
  await nextTick();
  fitPanes();
  focusActivePane();
}

async function reconnectTab(tabId?: string) {
  const config = connection.value;
  const tab = (tabId ? tabs.value.find((item) => item.id === tabId) : null) ?? focusedTab.value;
  if (!config) {
    terminalUiError.value = "Connection config not found";
    return;
  }
  if (!tab) {
    await openNewTab();
    return;
  }
  cancelAutoReconnectForTab(tab.id);
  terminalUiError.value = "";
  const size = paneSize();
  await sshWorkspaceStore.connectTab(props.connectionId, tab.id, config, size.cols, size.rows);
  await nextTick();
  fitPanes();
  focusActivePane();
}

async function reconnectActiveTab() {
  await reconnectTab(focusedTab.value?.id);
}

async function exportTerminalLog() {
  const tab = focusedTab.value;
  const content = stripAnsi(tab?.buffer || "");
  if (!content.trim()) {
    toast("当前终端暂无可导出的输出日志", 1800);
    return;
  }
  const safeHost = (connection.value?.host || "ssh").replace(/[^a-zA-Z0-9._-]+/g, "_");
  const stamp = new Date().toISOString().slice(0, 19).replace(/[:T]/g, "-");
  const filename = `ssh-${safeHost}-${stamp}.log`;
  try {
    if (isTauriRuntime(globalThis)) {
      const [{ save }, { writeTextFile }] = await Promise.all([
        import("@tauri-apps/plugin-dialog"),
        import("@tauri-apps/plugin-fs"),
      ]);
      const targetPath = await save({
        defaultPath: filename,
        filters: [{ name: "Terminal Log", extensions: ["log", "txt"] }],
      });
      if (!targetPath) return;
      await writeTextFile(targetPath, content);
      toast(`已导出终端日志: ${filename}`, 2200);
      return;
    }
    const blob = new Blob([content], { type: "text/plain;charset=utf-8" });
    const url = URL.createObjectURL(blob);
    const link = document.createElement("a");
    link.href = url;
    link.download = filename;
    link.click();
    URL.revokeObjectURL(url);
    toast(`已导出终端日志: ${filename}`, 2200);
  } catch (error) {
    handleTerminalCommandError(error);
  }
}

async function disconnectActiveTab() {
  const tab = focusedTab.value;
  if (!tab) return;
  cancelAutoReconnectForTab(tab.id);
  terminalUiError.value = "";
  await sshWorkspaceStore.disconnectTab(tab.id).catch(handleTerminalCommandError);
}

async function closeTab(tabId: string) {
  cancelAutoReconnectForTab(tabId);
  autoReconnectAttemptsByTabId.delete(tabId);
  previousTabStatusById.delete(tabId);
  if (splitTabId.value === tabId) {
    splitTabId.value = splitTabChoices.value.find((tab) => tab.id !== tabId)?.id ?? null;
    if (!splitTabId.value) splitOn.value = false;
  }
  await sshWorkspaceStore.closeTab(props.connectionId, tabId);
  await nextTick();
  fitPanes();
}

async function sendInput(data: string) {
  try {
    if (broadcastInput.value) {
      await sshWorkspaceStore.writeToConnectedTabs(props.connectionId, data);
      return;
    }
    const tab = focusedTab.value;
    if (!tab) return;
    await sshWorkspaceStore.writeToTab(tab.id, data);
  } catch (error) {
    handleTerminalCommandError(error);
  }
}

function handlePaneResize(tabId: string | undefined, cols: number, rows: number) {
  if (!tabId) return;
  paneDimsByTabId.value = { ...paneDimsByTabId.value, [tabId]: { cols, rows } };
  void sshWorkspaceStore.resizeTab(tabId, cols, rows).catch(handleTerminalCommandError);
}

function selectShellTab(tabId: string) {
  if (splitOn.value && tabId === splitTabId.value) {
    focusedPane.value = "split";
    return;
  }
  focusedPane.value = "primary";
  sshWorkspaceStore.setActiveTab(props.connectionId, tabId);
}

async function toggleSplit() {
  if (splitOn.value) {
    splitOn.value = false;
    focusedPane.value = "primary";
    void nextTick(fitPanes);
    return;
  }
  const currentId = activeTab.value?.id ?? null;
  if (tabs.value.length < 2) await openNewTab();
  if (currentId) sshWorkspaceStore.setActiveTab(props.connectionId, currentId);
  splitTabId.value = tabs.value.find((tab) => tab.id !== currentId)?.id ?? null;
  splitOn.value = !!splitTabId.value;
  focusedPane.value = "primary";
  void nextTick(fitPanes);
}

function clearTerminal() {
  const tab = focusedTab.value;
  if (!tab) return;
  sshWorkspaceStore.clearTabBuffer(tab.id);
  focusedXterm.value?.focus();
}

function submitTerminalCommand(command = commandInput.value) {
  const text = command.trimEnd();
  if (!text.trim()) return;
  const tab = focusedTab.value;
  if (!broadcastInput.value && (!tab || !tab.sessionId || tab.status !== "connected")) {
    terminalUiError.value = "SSH terminal is not connected";
    return;
  }
  if (broadcastInput.value && connectedTabCount.value === 0) {
    terminalUiError.value = "SSH terminal is not connected";
    return;
  }
  rememberSubmittedCommand(text);
  commandInput.value = "";
  void sendInput(`${text}\r`);
  focusActivePane();
}

function commandHistoryKey() {
  return `dbx-ssh-cmd-history:${props.connectionId}`;
}

function loadCommandHistory() {
  commandHistory.value = loadRecentList(commandHistoryKey());
  historyIndex.value = -1;
  historyDraft.value = "";
}

function rememberSubmittedCommand(command: string) {
  const next = rememberRecentItem(commandHistory.value, command.trim(), 50);
  commandHistory.value = next;
  historyIndex.value = -1;
  historyDraft.value = "";
  saveRecentList(commandHistoryKey(), next);
}

function onCommandInputKeydown(event: KeyboardEvent) {
  if (event.key === "Enter") {
    event.preventDefault();
    submitTerminalCommand();
    return;
  }
  if (event.key !== "ArrowUp" && event.key !== "ArrowDown") return;
  if (selectedCommandIsParameterized.value) return;
  event.preventDefault();
  if (historyIndex.value < 0) historyDraft.value = commandInput.value;
  const nextIndex = stepHistoryIndex(
    historyIndex.value,
    event.key === "ArrowUp" ? "up" : "down",
    commandHistory.value.length,
  );
  historyIndex.value = nextIndex;
  commandInput.value = nextIndex < 0 ? historyDraft.value : commandHistory.value[nextIndex] ?? historyDraft.value;
}

async function copySshCliCommand() {
  const command = sshCliCommand.value;
  if (!command) {
    toast("当前连接没有可复制的 SSH 命令", 2000);
    return;
  }
  try {
    await copyToClipboard(command);
    toast("已复制 SSH 命令（不含密码）", 2000);
  } catch (error) {
    handleTerminalCommandError(error);
  }
}

function useCommandTemplate(template: SshCommandTemplate | string | SshFavoriteCommand) {
  selectedCommandId.value = "";
  commandParameterValues.value = {};
  enabledOptionalConditionKeys.value = new Set();
  if (typeof template === "string") {
    commandInput.value = template;
  } else if ("command" in template && "raw" in template) {
    commandInput.value = template.command;
  } else {
    commandInput.value = template.command;
  }
  if (!showCommandBar.value) {
    showCommandBar.value = true;
    safeLocalStorageSet("dbx-ssh-show-cmd", "1");
  }
  void nextTick(fitPanes);
}

function commandTemplateLabel(id: string) {
  if (!id) return "手动输入命令";
  return commandTemplateOptions.find((option) => option.id === id)?.label ?? id;
}

function selectCommandTemplate(id: string, values: Record<string, string> = {}) {
  selectedCommandId.value = id;
  commandParameterValues.value = values;
  const template = selectedCommandTemplate.value;
  enabledOptionalConditionKeys.value = new Set(
    (template?.parameters ?? [])
      .filter((parameter) => parameter.optional && values[parameter.key]?.trim())
      .map(sshCommandOptionalConditionKey),
  );
  commandInput.value = template ? renderSshCommandTemplate(template, values, true) : "";
}

function prefillCommandTemplate(label: string, values: Record<string, string>) {
  const option = commandTemplateOptions.find((candidate) => candidate.template.label === label);
  if (option) {
    if (!showCommandBar.value) {
      showCommandBar.value = true;
      safeLocalStorageSet("dbx-ssh-show-cmd", "1");
    }
    selectCommandTemplate(option.id, values);
    void nextTick(fitPanes);
  }
}

function setCommandParameter(key: string, value: string) {
  commandParameterValues.value = { ...commandParameterValues.value, [key]: value };
  const template = selectedCommandTemplate.value;
  if (template) commandInput.value = renderSshCommandTemplate(template, commandParameterValues.value, true);
}

function addOptionalCondition(key: string) {
  enabledOptionalConditionKeys.value = new Set([...enabledOptionalConditionKeys.value, key]);
}

function removeOptionalCondition(key: string) {
  const condition = selectedCommandOptionalConditions.value.find((candidate) => candidate.key === key);
  if (!condition) return;
  const nextValues = { ...commandParameterValues.value };
  for (const parameterKey of condition.parameterKeys) delete nextValues[parameterKey];
  commandParameterValues.value = nextValues;
  enabledOptionalConditionKeys.value = new Set(
    [...enabledOptionalConditionKeys.value].filter((candidate) => candidate !== key),
  );
  const template = selectedCommandTemplate.value;
  if (template) commandInput.value = renderSshCommandTemplate(template, nextValues, true);
}

function isLastOptionalConditionParameter(parameter: SshCommandParameter) {
  if (!parameter.optional) return false;
  const condition = selectedCommandOptionalConditions.value.find(
    (candidate) => candidate.key === sshCommandOptionalConditionKey(parameter),
  );
  return condition?.parameterKeys[condition.parameterKeys.length - 1] === parameter.key;
}

function executeSelectedCommand() {
  const template = selectedCommandTemplate.value;
  if (!template || selectedCommandError.value) return;
  const command = renderSshCommandTemplate(template, commandParameterValues.value);
  commandInput.value = command;
  submitTerminalCommand(command);
}

async function addFavoriteCommand() {
  const command = favoriteCommandInput.value.trim();
  if (!command) return;
  const label = favoriteLabelInput.value.trim();
  const group = favoriteGroupInput.value.trim();
  favoriteCommandInput.value = "";
  favoriteLabelInput.value = "";
  await saveFavoriteCommand({ command, label, group });
}

async function saveSelectedCommandPreset() {
  const template = selectedCommandTemplate.value;
  if (!template || selectedCommandError.value) return;
  await saveFavoriteCommand({
    command: renderSshCommandTemplate(template, commandParameterValues.value),
    label: template.label,
    group: favoriteGroupInput.value.trim(),
  });
}

async function saveFavoriteCommand(input: { command: string; label?: string; group?: string }) {
  const command = input.command.trim();
  if (!command) return;
  if (favoriteCommands.value.some((item) => item.command === command)) {
    return;
  }
  const encoded = encodeSshFavoriteCommand({
    command,
    label: input.label,
    group: input.group ?? favoriteGroupInput.value.trim(),
  });
  if (!encoded) return;
  await settingsStore.updateDesktopSettings({
    ssh_command_favorites: {
      ...settingsStore.desktopSettings.ssh_command_favorites,
      [props.connectionId]: [...rawFavoriteCommands.value, encoded],
    },
  });
}

async function removeFavoriteCommand(favorite: SshFavoriteCommand | string) {
  const raw = typeof favorite === "string" ? favorite : favorite.raw;
  const nextCommands = rawFavoriteCommands.value.filter((item) => item !== raw);
  const nextFavorites = { ...settingsStore.desktopSettings.ssh_command_favorites };
  if (nextCommands.length === 0) {
    delete nextFavorites[props.connectionId];
  } else {
    nextFavorites[props.connectionId] = nextCommands;
  }
  await settingsStore.updateDesktopSettings({
    ssh_command_favorites: nextFavorites,
  });
}

async function renameFavoriteCommand(favorite: SshFavoriteCommand) {
  const label = window.prompt("收藏显示名", favorite.label || favorite.command)?.trim();
  if (label == null || label === "") return;
  const group = window.prompt("分组（可空）", favorite.group || "")?.trim() ?? favorite.group;
  const encoded = encodeSshFavoriteCommand({
    command: favorite.command,
    label,
    group,
  });
  const nextCommands = rawFavoriteCommands.value.map((item) => (item === favorite.raw ? encoded : item));
  await settingsStore.updateDesktopSettings({
    ssh_command_favorites: {
      ...settingsStore.desktopSettings.ssh_command_favorites,
      [props.connectionId]: nextCommands,
    },
  });
}

function exportFavoriteCommands() {
  const text = exportSshFavoriteCommands(rawFavoriteCommands.value);
  const blob = new Blob([text], { type: "application/json;charset=utf-8" });
  const url = URL.createObjectURL(blob);
  const anchor = document.createElement("a");
  const stamp = new Date().toISOString().slice(0, 19).replace(/[:T]/g, "-");
  anchor.href = url;
  anchor.download = `dbx-ssh-favorites-${props.connectionId.slice(0, 8)}-${stamp}.json`;
  anchor.click();
  URL.revokeObjectURL(url);
}

function triggerFavoriteImport() {
  favoriteImportInput.value?.click();
}

async function onFavoriteImportFile(event: Event) {
  const input = event.target as HTMLInputElement;
  const file = input.files?.[0];
  input.value = "";
  if (!file) return;
  try {
    const text = await file.text();
    const result = importSshFavoriteCommands(rawFavoriteCommands.value, text);
    await settingsStore.updateDesktopSettings({
      ssh_command_favorites: {
        ...settingsStore.desktopSettings.ssh_command_favorites,
        [props.connectionId]: result.next,
      },
    });
    terminalUiError.value =
      result.added > 0
        ? `已导入 ${result.added} 条收藏${result.skipped ? `，跳过 ${result.skipped} 条` : ""}`
        : result.skipped
          ? `未新增收藏（跳过 ${result.skipped} 条）`
          : "导入文件为空";
  } catch (error) {
    terminalUiError.value = error instanceof Error ? error.message : String(error);
  }
}

function toggleFilePane() {
  showFiles.value = !showFiles.value;
  void nextTick(fitPanes);
}

function onWorkspaceResized(payload: Parameters<typeof onSshWorkspaceResized>[0]) {
  if (showFiles.value) onSshWorkspaceResized(payload);
  fitPanes();
}

function resetWorkspaceLayout() {
  resetSshWorkspaceSizes();
  void nextTick(fitPanes);
}

function toggleQuickBar() {
  showQuickBar.value = !showQuickBar.value;
  safeLocalStorageSet("dbx-ssh-show-quick", showQuickBar.value ? "1" : "0");
  void nextTick(fitPanes);
}

function toggleCommandBar() {
  showCommandBar.value = !showCommandBar.value;
  safeLocalStorageSet("dbx-ssh-show-cmd", showCommandBar.value ? "1" : "0");
  void nextTick(fitPanes);
}

function toggleTunnelPanel() {
  const nextVisible = !showTunnels.value;
  showTunnels.value = nextVisible;
  if (nextVisible) {
    prefillTunnelTarget(false);
    void loadTunnels();
  }
  void nextTick(fitPanes);
}

function toggleDockerPanel() {
  showDockerPanel.value = !showDockerPanel.value;
  safeLocalStorageSet("dbx-ssh-show-docker", showDockerPanel.value ? "1" : "0");
  void nextTick(fitPanes);
}

function stopHostStatsPolling() {
  hostStatsSessionToken += 1;
  if (hostStatsTimer != null) {
    window.clearTimeout(hostStatsTimer);
    hostStatsTimer = undefined;
  }
}

async function fetchHostStatsOnce(token: number) {
  if (token !== hostStatsSessionToken || !showHostStats.value || hostStatsPaused.value) return;
  if (document.visibilityState !== "visible") {
    hostStatsTimer = window.setTimeout(() => void fetchHostStatsOnce(token), 5000);
    return;
  }
  hostStatsLoading.value = true;
  try {
    const result = await api.sshHostStats(props.connectionId);
    if (token !== hostStatsSessionToken) return;
    hostStats.value = result;
    hostStatsError.value = "";
  } catch (error) {
    if (token !== hostStatsSessionToken) return;
    hostStatsError.value = error instanceof Error ? error.message : String(error);
  } finally {
    if (token === hostStatsSessionToken) {
      hostStatsLoading.value = false;
      if (showHostStats.value && !hostStatsPaused.value) {
        hostStatsTimer = window.setTimeout(() => void fetchHostStatsOnce(token), 5000);
      }
    }
  }
}

function startHostStatsPolling() {
  stopHostStatsPolling();
  if (!showHostStats.value || hostStatsPaused.value) return;
  const token = hostStatsSessionToken;
  void fetchHostStatsOnce(token);
}

function refreshHostStatsNow() {
  stopHostStatsPolling();
  const token = hostStatsSessionToken;
  const wasPaused = hostStatsPaused.value;
  hostStatsPaused.value = false;
  void fetchHostStatsOnce(token).finally(() => {
    if (wasPaused) {
      hostStatsPaused.value = true;
      stopHostStatsPolling();
    }
  });
}

function toggleHostStatsPaused() {
  hostStatsPaused.value = !hostStatsPaused.value;
  if (hostStatsPaused.value) {
    stopHostStatsPolling();
  } else {
    startHostStatsPolling();
  }
}

function toggleHostStats() {
  showHostStats.value = !showHostStats.value;
  safeLocalStorageSet("dbx-ssh-show-stats", showHostStats.value ? "1" : "0");
  if (showHostStats.value) {
    hostStatsPaused.value = false;
    startHostStatsPolling();
  } else {
    stopHostStatsPolling();
    showHostInspection.value = false;
  }
  void nextTick(fitPanes);
}

function hostMetricClass(percent: number | null | undefined, warnAt = 75, dangerAt = 90) {
  if (percent == null) return "border-border bg-background text-muted-foreground";
  if (percent >= dangerAt) return "border-destructive/40 bg-destructive/10 text-destructive";
  if (percent >= warnAt) return "border-amber-500/40 bg-amber-500/10 text-amber-600";
  return "border-emerald-500/30 bg-emerald-500/10 text-emerald-600";
}

function formatMemSummary(stats: SshHostStats): string {
  if (stats.mem_used_mb == null || stats.mem_total_mb == null) return "-";
  if (stats.mem_total_mb >= 1024) {
    const usedGb = (stats.mem_used_mb / 1024).toFixed(1);
    const totalGb = (stats.mem_total_mb / 1024).toFixed(1);
    return `${usedGb}/${totalGb}G`;
  }
  return `${stats.mem_used_mb}/${stats.mem_total_mb}M`;
}

function handleTabCwdChange(tabId: string | undefined, path: string) {
  if (!tabId || !path) return;
  terminalCwdByTabId.value = { ...terminalCwdByTabId.value, [tabId]: path };
}

function syncSftpToTerminalCwd() {
  const tab = focusedTab.value;
  if (!tab) {
    toast("当前没有活动 SSH 标签", 1800);
    return;
  }
  const detected = terminalCwdByTabId.value[tab.id] || extractTerminalCwd(tab.buffer, connection.value?.username);
  if (!detected) {
    toast("未检测到终端当前目录（可先在终端执行 pwd 后再同步）", 2400);
    return;
  }
  if (!showFiles.value) {
    showFiles.value = true;
    void nextTick(fitPanes);
  }
  const now = Date.now();
  syncedSftpAt.value = now;
  syncedSftpTarget.value = { path: detected, requestId: `terminal-cwd-${now}` };
  toast(`SFTP 已同步到 ${detected}`, 1800);
}

function parsePortInput(value: string, label: string, allowAuto: boolean) {
  const trimmed = value.trim();
  if (allowAuto && trimmed === "") return 0;
  const port = Number(trimmed);
  const min = allowAuto ? 0 : 1;
  if (!Number.isInteger(port) || port < min || port > 65535) {
    throw new Error(`${label} must be ${min}-${65535}`);
  }
  return port;
}

function prefillTunnelTarget(force: boolean) {
  const target = tunnelTarget.value;
  if (!target) return;
  if (force || !tunnelLocalHost.value.trim()) tunnelLocalHost.value = "127.0.0.1";
  if (force || !tunnelRemoteHost.value.trim()) tunnelRemoteHost.value = target.host;
  if (force || !tunnelRemotePort.value.trim()) tunnelRemotePort.value = target.port;
}

function applyCurrentConnectionTarget() {
  prefillTunnelTarget(true);
  tunnelLocalPort.value = "";
  formProbe.value = null;
}

function applyTunnelPreset(preset: TunnelPreset) {
  const target = tunnelTarget.value;
  tunnelLocalHost.value = "127.0.0.1";
  tunnelLocalPort.value = preset.localPort;
  tunnelRemoteHost.value = target?.host || "127.0.0.1";
  tunnelRemotePort.value = preset.remotePort;
  formProbe.value = null;
}

function validateLocalHost(value: string) {
  const host = value.trim();
  if (!host) throw new Error("Local bind host is required");
  if (host === "127.0.0.1" || host === "localhost" || host === "0.0.0.0") return host;
  throw new Error("Local bind host only supports 127.0.0.1, localhost, or 0.0.0.0");
}

function formatTunnelAge(startedAtMs: number) {
  const elapsed = Math.max(0, tunnelNowMs.value - startedAtMs);
  const seconds = Math.floor(elapsed / 1000);
  if (seconds < 60) return `${seconds}s`;
  const minutes = Math.floor(seconds / 60);
  if (minutes < 60) return `${minutes}m`;
  const hours = Math.floor(minutes / 60);
  return `${hours}h ${minutes % 60}m`;
}

function probeStatusText(result: TunnelProbeView) {
  if (result.target_reachable) return `Reachable ${result.elapsed_ms}ms`;
  if (result.ssh_connected) return `Target unreachable ${result.elapsed_ms}ms`;
  return `SSH failed ${result.elapsed_ms}ms`;
}

function probeStatusClass(result: TunnelProbeView) {
  if (result.target_reachable) return "border-emerald-500/30 bg-emerald-500/10 text-emerald-700";
  if (result.ssh_connected) return "border-amber-500/30 bg-amber-500/10 text-amber-700";
  return "border-destructive/30 bg-destructive/10 text-destructive";
}

async function probeTunnelTarget(remoteHost: string, remotePort: number, tunnelId = "") {
  const key = tunnelId || "__form";
  probingTunnelId.value = key;
  tunnelError.value = "";
  try {
    const result = await api.sshTunnelProbe(props.connectionId, {
      remote_host: remoteHost,
      remote_port: remotePort,
    });
    const view = { ...result, checked_at_ms: Date.now() };
    if (tunnelId) {
      probeByTunnelId.value = { ...probeByTunnelId.value, [tunnelId]: view };
    } else {
      formProbe.value = view;
    }
  } catch (error) {
    tunnelError.value = error instanceof Error ? error.message : String(error);
  } finally {
    probingTunnelId.value = "";
  }
}

async function probeCurrentTunnelTarget() {
  try {
    const remoteHost = tunnelRemoteHost.value.trim();
    if (!remoteHost) throw new Error("Remote host is required");
    const remotePort = parsePortInput(tunnelRemotePort.value, "Remote port", false);
    await probeTunnelTarget(remoteHost, remotePort);
  } catch (error) {
    tunnelError.value = error instanceof Error ? error.message : String(error);
  }
}

async function probeTunnel(tunnel: SshLocalForwardInfo) {
  await probeTunnelTarget(tunnel.remote_host, tunnel.remote_port, tunnel.tunnel_id);
}

async function loadTunnels() {
  tunnelLoading.value = true;
  tunnelError.value = "";
  try {
    tunnels.value = await api.sshTunnelList(props.connectionId);
  } catch (error) {
    tunnelError.value = error instanceof Error ? error.message : String(error);
  } finally {
    tunnelLoading.value = false;
  }
}

async function startTunnel() {
  tunnelStarting.value = true;
  tunnelError.value = "";
  try {
    const localHost = validateLocalHost(tunnelLocalHost.value);
    const remoteHost = tunnelRemoteHost.value.trim();
    if (!remoteHost) throw new Error("Remote host is required");
    const localPort = parsePortInput(tunnelLocalPort.value, "Local port", true);
    const remotePort = parsePortInput(tunnelRemotePort.value, "Remote port", false);
    const started = await api.sshTunnelStart(props.connectionId, {
      local_host: localHost,
      local_port: localPort,
      remote_host: remoteHost,
      remote_port: remotePort,
    });
    tunnelLocalHost.value = started.local_host;
    tunnelLocalPort.value = String(started.local_port);
    tunnelRemoteHost.value = started.remote_host;
    tunnelRemotePort.value = String(started.remote_port);
    lastStartedTunnelId.value = started.tunnel_id;
    tunnels.value = await api.sshTunnelList(props.connectionId);
    rememberRecentTunnel(started.local_port, started.remote_port);
    void probeTunnel(started);
  } catch (error) {
    tunnelError.value = error instanceof Error ? error.message : String(error);
  } finally {
    tunnelStarting.value = false;
  }
}

function saveCurrentTunnelProfile() {
  try {
    const localHost = validateLocalHost(tunnelLocalHost.value);
    const remoteHost = tunnelRemoteHost.value.trim();
    if (!remoteHost) throw new Error("Remote host is required");
    parsePortInput(tunnelLocalPort.value, "Local port", true);
    parsePortInput(tunnelRemotePort.value, "Remote port", false);
    const next = upsertSavedSshTunnel(savedTunnels.value, {
      label: tunnelAlias.value,
      localHost,
      localPort: tunnelLocalPort.value.trim(),
      remoteHost,
      remotePort: tunnelRemotePort.value.trim(),
    });
    savedTunnels.value = next;
    saveSshTunnelList(props.connectionId, next);
    tunnelAlias.value = "";
    tunnelError.value = "";
    toast("已保存为本机常用隧道", 1600);
  } catch (error) {
    tunnelError.value = error instanceof Error ? error.message : String(error);
  }
}

function deleteSavedTunnelProfile(id: string) {
  const next = removeSavedSshTunnel(savedTunnels.value, id);
  savedTunnels.value = next;
  saveSshTunnelList(props.connectionId, next);
}

function isSavedTunnelRunning(profile: SavedSshTunnel): boolean {
  return tunnels.value.some(
    (item) =>
      item.remote_host === profile.remoteHost &&
      String(item.remote_port) === profile.remotePort &&
      (!profile.localPort || String(item.local_port) === profile.localPort),
  );
}

async function startSavedTunnelProfile(profile: SavedSshTunnel) {
  tunnelLocalHost.value = profile.localHost || "127.0.0.1";
  tunnelLocalPort.value = profile.localPort;
  tunnelRemoteHost.value = profile.remoteHost;
  tunnelRemotePort.value = profile.remotePort;
  await startTunnel();
}

async function startAllSavedTunnels() {
  const pending = savedTunnels.value.filter((item) => !isSavedTunnelRunning(item));
  if (!pending.length) {
    toast("所有常用隧道均已在运行", 1600);
    return;
  }
  startingAllSavedTunnels.value = true;
  tunnelError.value = "";
  let startedCount = 0;
  try {
    for (const profile of pending) {
      const localHost = validateLocalHost(profile.localHost || "127.0.0.1");
      const localPort = parsePortInput(profile.localPort, "Local port", true);
      const remotePort = parsePortInput(profile.remotePort, "Remote port", false);
      const started = await api.sshTunnelStart(props.connectionId, {
        local_host: localHost,
        local_port: localPort,
        remote_host: profile.remoteHost,
        remote_port: remotePort,
      });
      lastStartedTunnelId.value = started.tunnel_id;
      startedCount += 1;
      void probeTunnel(started);
    }
    tunnels.value = await api.sshTunnelList(props.connectionId);
    toast(`已一键启动 ${startedCount} 条常用隧道`, 2000);
  } catch (error) {
    tunnelError.value = error instanceof Error ? error.message : String(error);
    tunnels.value = await api.sshTunnelList(props.connectionId).catch(() => tunnels.value);
  } finally {
    startingAllSavedTunnels.value = false;
  }
}

async function stopTunnel(tunnel: SshLocalForwardInfo) {
  stoppingTunnelId.value = tunnel.tunnel_id;
  tunnelError.value = "";
  try {
    await api.sshTunnelStop(tunnel.tunnel_id);
    tunnels.value = tunnels.value.filter((item) => item.tunnel_id !== tunnel.tunnel_id);
    if (lastStartedTunnelId.value === tunnel.tunnel_id) lastStartedTunnelId.value = "";
    if (copiedTunnelId.value === tunnel.tunnel_id) copiedTunnelId.value = "";
    if (probeByTunnelId.value[tunnel.tunnel_id]) {
      const next = { ...probeByTunnelId.value };
      delete next[tunnel.tunnel_id];
      probeByTunnelId.value = next;
    }
  } catch (error) {
    tunnelError.value = error instanceof Error ? error.message : String(error);
  } finally {
    stoppingTunnelId.value = "";
  }
}

async function copyTunnelEndpoint(tunnel: SshLocalForwardInfo) {
  try {
    await copyToClipboard(`${tunnel.local_host}:${tunnel.local_port}`);
    copiedTunnelId.value = tunnel.tunnel_id;
    if (copiedTunnelTimer != null) window.clearTimeout(copiedTunnelTimer);
    copiedTunnelTimer = window.setTimeout(() => {
      if (copiedTunnelId.value === tunnel.tunnel_id) copiedTunnelId.value = "";
    }, 1200);
  } catch (error) {
    tunnelError.value = error instanceof Error ? error.message : String(error);
  }
}

let globalKeydownHandler: ((event: KeyboardEvent) => void) | null = null;
let globalClickHandler: (() => void) | null = null;

watch(
  () => tabs.value.map((tab) => `${tab.id}:${tab.status}:${tab.manualDisconnect ? "1" : "0"}`).join("|"),
  () => {
    const activeIds = new Set<string>();
    for (const tab of tabs.value) {
      activeIds.add(tab.id);
      const prev = previousTabStatusById.get(tab.id);
      if (tab.status === "connected") {
        autoReconnectAttemptsByTabId.set(tab.id, 0);
        cancelAutoReconnectForTab(tab.id);
      } else if (
        autoReconnect.value &&
        !tab.manualDisconnect &&
        prev === "connected" &&
        (tab.status === "disconnected" || tab.status === "error")
      ) {
        scheduleAutoReconnect(tab.id);
      } else if (tab.manualDisconnect) {
        cancelAutoReconnectForTab(tab.id);
      }
      previousTabStatusById.set(tab.id, tab.status);
    }
    for (const oldId of [...previousTabStatusById.keys()]) {
      if (!activeIds.has(oldId)) {
        previousTabStatusById.delete(oldId);
        autoReconnectAttemptsByTabId.delete(oldId);
        cancelAutoReconnectForTab(oldId);
      }
    }
  },
  { immediate: true },
);

watch(
  () => props.connectionId,
  async () => {
    cancelAllAutoReconnects();
    previousTabStatusById.clear();
    autoReconnectAttemptsByTabId.clear();
    splitOn.value = false;
    splitTabId.value = null;
    focusedPane.value = "primary";
    hostStats.value = null;
    hostStatsError.value = "";
    showHostInspection.value = false;
    hostInspection.value = null;
    hostInspectionError.value = "";
    tabMenuOpen.value = false;
    renamingTabId.value = null;
    terminalCwdByTabId.value = {};
    syncedSftpTarget.value = undefined;
    applyCurrentConnectionTarget();
    savedTunnels.value = loadSavedSshTunnels(props.connectionId);
    tunnelAlias.value = "";
    loadCommandHistory();
    await ensureInitialTab();
    void loadTunnels();
    if (showHostStats.value) startHostStatsPolling();
    else stopHostStatsPolling();
  },
);

watch(
  () => activeTab.value?.id,
  (tabId, previousId) => {
    terminalUiError.value = "";
    commandInput.value = "";
    if (splitOn.value && tabId && tabId === splitTabId.value) {
      splitTabId.value = previousId ?? splitTabChoices.value[0]?.id ?? null;
      if (!splitTabId.value) splitOn.value = false;
    }
    void nextTick(() => {
      fitPanes();
      focusActivePane();
    });
  },
);

watch(
  [showFiles, showTunnels, showCommandBar, showQuickBar, showDockerPanel, showHostStats, showHostInspection, splitOn],
  () => {
    void nextTick(fitPanes);
  },
);

let isViewActive = true;

function startTunnelClock() {
  if (tunnelClockTimer != null) window.clearInterval(tunnelClockTimer);
  tunnelNowMs.value = Date.now();
  tunnelClockTimer = window.setInterval(() => {
    tunnelNowMs.value = Date.now();
  }, 1000);
}

function stopTunnelClock() {
  if (tunnelClockTimer != null) {
    window.clearInterval(tunnelClockTimer);
    tunnelClockTimer = undefined;
  }
}

onMounted(async () => {
  isViewActive = true;
  prefillTunnelTarget(false);
  loadCommandHistory();
  startTunnelClock();
  windowResizeHandler = () => {
    if (isViewActive) fitPanes();
  };
  visibilityHandler = () => {
    if (isViewActive && document.visibilityState === "visible") fitPanes();
  };
  globalKeydownHandler = (event: KeyboardEvent) => {
    if (!isViewActive) return;
    if ((event.ctrlKey || event.metaKey) && event.shiftKey && event.key.toLowerCase() === "p") {
      event.preventDefault();
      commandPaletteOpen.value = true;
    }
  };
  globalClickHandler = () => {
    if (tabMenuOpen.value) tabMenuOpen.value = false;
  };
  window.addEventListener("resize", windowResizeHandler);
  window.addEventListener("keydown", globalKeydownHandler);
  window.addEventListener("click", globalClickHandler);
  document.addEventListener("visibilitychange", visibilityHandler);
  await settingsStore.initDesktopSettings().catch(() => {});
  await ensureInitialTab();
  void loadTunnels();
  if (showHostStats.value && !hostStatsPaused.value) startHostStatsPolling();
});

onDeactivated(() => {
  isViewActive = false;
  tabMenuOpen.value = false;
  stopHostStatsPolling();
  stopTunnelClock();
});

onActivated(() => {
  isViewActive = true;
  startTunnelClock();
  if (showHostStats.value && !hostStatsPaused.value) startHostStatsPolling();
  void nextTick(fitPanes);
});

onBeforeUnmount(() => {
  isViewActive = false;
  stopHostStatsPolling();
  cancelAllAutoReconnects();
  stopTunnelClock();
  if (copiedTunnelTimer != null) window.clearTimeout(copiedTunnelTimer);
  if (windowResizeHandler) window.removeEventListener("resize", windowResizeHandler);
  if (globalKeydownHandler) window.removeEventListener("keydown", globalKeydownHandler);
  if (globalClickHandler) window.removeEventListener("click", globalClickHandler);
  if (visibilityHandler) document.removeEventListener("visibilitychange", visibilityHandler);
  windowResizeHandler = null;
  globalKeydownHandler = null;
  globalClickHandler = null;
  visibilityHandler = null;
});
</script>

<template>
  <div class="flex h-full min-h-0 bg-background">
    <Splitpanes class="ssh-workspace-splitpanes h-full min-h-0 w-full" @resized="onWorkspaceResized">
      <Pane :size="showFiles ? sshWorkspaceSizes[0] : 100" :min-size="showFiles ? 30 : 100" class="min-w-0">
        <div class="flex h-full min-h-0 min-w-0 flex-col">
          <div class="flex h-10 shrink-0 items-center gap-1.5 border-b px-3">
            <TerminalSquare class="size-4 shrink-0 text-muted-foreground" />
            <div class="flex min-w-0 flex-1 items-center gap-2 overflow-hidden text-sm font-medium">
              <span class="truncate">{{ connection?.name || "SSH" }}</span>
              <span v-if="endpoint" class="truncate font-mono text-xs font-normal text-muted-foreground">
                {{ endpoint }}
              </span>
              <span
                v-if="jumpHopCount > 0"
                class="shrink-0 rounded border border-sky-500/30 bg-sky-500/10 px-1.5 py-0.5 text-[10px] font-medium text-sky-600 dark:text-sky-400"
                :title="`通过 ${jumpHopCount} 级 SSH 跳板机连接`"
              >
                经 {{ jumpHopCount }} 跳
              </span>
            </div>
            <span
              class="inline-flex shrink-0 items-center gap-1.5 rounded-full border px-2 py-0.5 text-[11px] font-medium"
              :class="{
                'border-emerald-500/30 bg-emerald-500/10 text-emerald-600 dark:text-emerald-400': status === 'connected',
                'border-amber-500/30 bg-amber-500/10 text-amber-600 dark:text-amber-400': status === 'connecting',
                'border-destructive/30 bg-destructive/10 text-destructive': status === 'error',
                'border-border bg-muted text-muted-foreground': status === 'disconnected',
              }"
            >
              <span
                class="size-1.5 rounded-full"
                :class="{
                  'bg-emerald-500': status === 'connected',
                  'animate-pulse bg-amber-500': status === 'connecting',
                  'bg-destructive': status === 'error',
                  'bg-muted-foreground/60': status === 'disconnected',
                }"
              />
              {{ statusText }}
            </span>

            <div class="mx-0.5 h-4 w-px shrink-0 bg-border" />

            <!-- Group 1: Monitor / Docker / Tunnel / Quick Command Palette -->
            <Button
              type="button"
              variant="ghost"
              size="icon"
              class="relative size-7"
              :class="{ 'bg-accent text-accent-foreground': showHostStats }"
              :title="showHostStats ? '隐藏主机资源监控' : '显示主机资源监控 (CPU/内存/磁盘/进程)'"
              :aria-label="showHostStats ? '隐藏主机资源监控' : '显示主机资源监控'"
              @click="toggleHostStats"
            >
              <Cpu class="size-3.5" />
            </Button>
            <Button
              type="button"
              variant="ghost"
              size="icon"
              class="relative size-7"
              :class="{ 'bg-accent text-accent-foreground': showDockerPanel }"
              title="Docker 容器面板"
              aria-label="Docker 容器面板"
              @click="toggleDockerPanel"
            >
              <Container class="size-3.5" />
            </Button>
            <Button
              type="button"
              variant="ghost"
              size="icon"
              class="relative size-7"
              :class="{ 'bg-accent text-accent-foreground': showTunnels }"
              :title="showTunnels ? '收起端口转发隧道' : '展开端口转发隧道'"
              :aria-label="showTunnels ? '收起隧道' : '展开隧道'"
              @click="toggleTunnelPanel"
            >
              <Network class="size-3.5" />
              <span
                v-if="tunnels.length"
                class="absolute -right-0.5 -top-0.5 flex h-3.5 min-w-3.5 items-center justify-center rounded-full bg-primary px-0.5 text-[9px] text-primary-foreground"
              >
                {{ tunnels.length }}
              </span>
            </Button>
            <Button
              type="button"
              variant="ghost"
              size="icon"
              class="size-7"
              title="快捷命令浮窗 (Ctrl+Shift+P)"
              aria-label="快捷命令浮窗"
              @click="commandPaletteOpen = true"
            >
              <Command class="size-3.5" />
            </Button>

            <div class="mx-0.5 h-4 w-px shrink-0 bg-border" />

            <!-- Group 2: Split / SFTP -->
            <Button
              type="button"
              variant="ghost"
              size="icon"
              class="size-7"
              :class="{ 'bg-accent text-accent-foreground': splitOn }"
              title="左右分屏终端"
              aria-label="左右分屏终端"
              @click="toggleSplit"
            >
              <Columns2 class="size-3.5" />
            </Button>
            <Button
              type="button"
              variant="ghost"
              size="icon"
              class="size-7"
              :class="{ 'bg-accent text-accent-foreground': showFiles }"
              :title="showFiles ? '隐藏 SFTP 文件栏' : '显示 SFTP 文件栏'"
              :aria-label="showFiles ? '隐藏 SFTP' : '显示 SFTP'"
              @click="toggleFilePane"
            >
              <PanelRightClose v-if="showFiles" class="size-3.5" />
              <PanelRightOpen v-else class="size-3.5" />
            </Button>

            <div class="mx-0.5 h-4 w-px shrink-0 bg-border" />

            <!-- Group 3: Appearance & More Menu -->
            <DropdownMenu>
              <DropdownMenuTrigger as-child>
                <Button
                  type="button"
                  variant="ghost"
                  size="icon"
                  class="size-7"
                  :title="`终端外观与配色 (${activeThemeLabel})`"
                  aria-label="终端外观与配色"
                >
                  <Palette class="size-3.5" />
                </Button>
              </DropdownMenuTrigger>
              <DropdownMenuContent align="end" class="w-52">
                <DropdownMenuLabel class="text-[11px] text-muted-foreground">终端配色方案</DropdownMenuLabel>
                <DropdownMenuItem
                  v-for="option in SSH_TERMINAL_THEME_OPTIONS"
                  :key="option.id"
                  class="flex items-center gap-2 text-xs"
                  @select="setTerminalTheme(option.id)"
                >
                  <span
                    class="inline-flex size-3.5 shrink-0 items-center justify-center rounded-full border border-border"
                    :style="
                      option.previewBg
                        ? { background: `linear-gradient(135deg, ${option.previewBg} 55%, ${option.previewAccent} 55%)` }
                        : undefined
                    "
                  />
                  <span class="flex-1 truncate">{{ option.label }}</span>
                  <Check v-if="terminalThemeId === option.id" class="size-3.5 text-primary" />
                </DropdownMenuItem>
                <DropdownMenuSeparator />
                <DropdownMenuLabel class="text-[11px] text-muted-foreground">光标样式</DropdownMenuLabel>
                <DropdownMenuItem class="flex items-center justify-between text-xs" @select="setCursorStyle('block')">
                  <span>块状 (Block)</span>
                  <Check v-if="cursorStyle === 'block'" class="size-3.5 text-primary" />
                </DropdownMenuItem>
                <DropdownMenuItem class="flex items-center justify-between text-xs" @select="setCursorStyle('bar')">
                  <span>竖线 (Bar)</span>
                  <Check v-if="cursorStyle === 'bar'" class="size-3.5 text-primary" />
                </DropdownMenuItem>
                <DropdownMenuItem class="flex items-center justify-between text-xs" @select="setCursorStyle('underline')">
                  <span>下划线 (Underline)</span>
                  <Check v-if="cursorStyle === 'underline'" class="size-3.5 text-primary" />
                </DropdownMenuItem>
                <DropdownMenuSeparator />
                <DropdownMenuItem class="flex items-center justify-between text-xs" @select="toggleCursorBlink">
                  <span>光标闪烁</span>
                  <Check v-if="cursorBlink" class="size-3.5 text-primary" />
                </DropdownMenuItem>
                <DropdownMenuItem class="flex items-center justify-between text-xs" @select="toggleLogHighlight">
                  <span>日志关键词高亮</span>
                  <Check v-if="logHighlight" class="size-3.5 text-primary" />
                </DropdownMenuItem>
              </DropdownMenuContent>
            </DropdownMenu>

            <DropdownMenu>
              <DropdownMenuTrigger as-child>
                <Button
                  type="button"
                  variant="ghost"
                  size="icon"
                  class="size-7"
                  title="更多终端工具与偏好"
                  aria-label="更多终端工具与偏好"
                >
                  <MoreHorizontal class="size-3.5" />
                </Button>
              </DropdownMenuTrigger>
              <DropdownMenuContent align="end" class="w-56">
                <DropdownMenuLabel class="text-[11px] text-muted-foreground">快捷面板</DropdownMenuLabel>
                <DropdownMenuItem class="flex items-center justify-between text-xs" @select="toggleCommandBar">
                  <span class="inline-flex items-center gap-2"><Play class="size-3.5" /> 运维命令栏</span>
                  <Check v-if="showCommandBar" class="size-3.5 text-primary" />
                </DropdownMenuItem>
                <DropdownMenuItem class="flex items-center justify-between text-xs" @select="toggleQuickBar">
                  <span class="inline-flex items-center gap-2"><Star class="size-3.5" /> 快捷收藏栏</span>
                  <Check v-if="showQuickBar" class="size-3.5 text-primary" />
                </DropdownMenuItem>
                <DropdownMenuSeparator />
                <DropdownMenuLabel class="text-[11px] text-muted-foreground">终端交互</DropdownMenuLabel>
                <DropdownMenuItem
                  class="flex items-center justify-between text-xs"
                  :disabled="connectedTabCount < 2"
                  @select="broadcastInput = !broadcastInput"
                >
                  <span class="inline-flex items-center gap-2"><Radio class="size-3.5" /> 广播输入到全部标签</span>
                  <Check v-if="broadcastInput" class="size-3.5 text-primary" />
                </DropdownMenuItem>
                <DropdownMenuItem class="flex items-center justify-between text-xs" @select="toggleCopyOnSelect">
                  <span class="inline-flex items-center gap-2"><ClipboardCopy class="size-3.5" /> 选中即复制</span>
                  <Check v-if="copyOnSelect" class="size-3.5 text-primary" />
                </DropdownMenuItem>
                <DropdownMenuItem
                  class="flex items-center justify-between text-xs"
                  @select="setRightClickMode(rightClickMode === 'menu' ? 'xshell' : 'menu')"
                >
                  <span>右键行为</span>
                  <span class="rounded bg-muted px-1.5 py-0.5 text-[10px] text-muted-foreground">
                    {{ rightClickMode === "xshell" ? "Xshell 模式" : "完整菜单" }}
                  </span>
                </DropdownMenuItem>
                <DropdownMenuItem class="flex items-center justify-between text-xs" @select="toggleAutoReconnect">
                  <span class="inline-flex items-center gap-2"><PlugZap class="size-3.5" /> 异常断线自动重连</span>
                  <Check v-if="autoReconnect" class="size-3.5 text-primary" />
                </DropdownMenuItem>
                <DropdownMenuSeparator />
                <DropdownMenuItem class="flex items-center gap-2 text-xs" @select="syncSftpToTerminalCwd">
                  <FolderSync class="size-3.5" /> 同步当前目录到 SFTP
                </DropdownMenuItem>
                <DropdownMenuItem class="flex items-center gap-2 text-xs" @select="exportTerminalLog">
                  <FileDown class="size-3.5" /> 导出终端日志 (.log)
                </DropdownMenuItem>
                <DropdownMenuItem
                  class="flex items-center gap-2 text-xs"
                  :disabled="!sshCliCommand"
                  @select="copySshCliCommand"
                >
                  <Copy class="size-3.5" /> 复制 SSH CLI 命令
                </DropdownMenuItem>
                <DropdownMenuItem class="flex items-center gap-2 text-xs" @select="clearTerminal">
                  <Eraser class="size-3.5" /> 清空当前终端 (Ctrl+Shift+K)
                </DropdownMenuItem>
                <DropdownMenuItem class="flex items-center gap-2 text-xs" @select="resetWorkspaceLayout">
                  <RotateCcw class="size-3.5" /> 重置分栏比例
                </DropdownMenuItem>
              </DropdownMenuContent>
            </DropdownMenu>

            <div class="mx-0.5 h-4 w-px shrink-0 bg-border" />

            <!-- Group 4: Session Controls -->
            <Button
              type="button"
              variant="ghost"
              size="icon"
              class="size-7"
              :title="status === 'connected' ? '重新连接' : '连接'"
              :aria-label="status === 'connected' ? '重新连接' : '连接'"
              :disabled="status === 'connecting'"
              @click="reconnectActiveTab"
            >
              <RefreshCw class="size-3.5" :class="{ 'animate-spin': status === 'connecting' }" />
            </Button>
            <Button
              type="button"
              variant="ghost"
              size="icon"
              class="size-7"
              title="断开当前标签"
              aria-label="断开当前标签"
              :disabled="!canDisconnect"
              @click="disconnectActiveTab"
            >
              <Square class="size-3.5" />
            </Button>
          </div>

          <div class="flex h-9 shrink-0 items-center gap-1 overflow-x-auto border-b bg-muted/10 px-2">
            <div
              v-for="tab in tabs"
              :key="tab.id"
              class="group flex h-7 min-w-0 max-w-[220px] shrink-0 items-center gap-1 rounded-md border px-1.5 text-xs transition-colors"
              :class="
                activeTab?.id === tab.id
                  ? 'border-primary/60 bg-primary/10 text-foreground shadow-xs'
                  : splitOn && splitTabId === tab.id
                    ? 'border-sky-500/50 bg-sky-500/10 text-foreground'
                    : 'border-transparent bg-background/70 text-muted-foreground hover:border-border hover:bg-accent/60'
              "
              @contextmenu.stop.prevent="openTabContextMenu($event, tab.id)"
            >
              <template v-if="renamingTabId === tab.id">
                <input
                  v-model="renamingTabTitle"
                  type="text"
                  class="h-5 w-28 rounded border border-primary bg-background px-1 text-xs text-foreground outline-none"
                  autofocus
                  @keydown.enter.prevent="commitRenameTab"
                  @keydown.esc.prevent="cancelRenameTab"
                  @blur="commitRenameTab"
                  @click.stop
                />
              </template>
              <button
                v-else
                type="button"
                class="flex min-w-0 flex-1 items-center gap-1.5 rounded px-0.5"
                title="双击重命名，右键更多操作"
                @click="selectShellTab(tab.id)"
                @dblclick.stop="startRenameTab(tab.id, tab.title)"
              >
                <span
                  class="size-1.5 shrink-0 rounded-full"
                  :class="{
                    'bg-emerald-500': tab.status === 'connected',
                    'animate-pulse bg-amber-500': tab.status === 'connecting',
                    'bg-destructive': tab.status === 'error',
                    'bg-muted-foreground/50': tab.status === 'disconnected',
                  }"
                />
                <span class="truncate">{{ tab.title }}</span>
                <span
                  v-if="autoReconnectCountdownByTabId[tab.id]"
                  class="shrink-0 rounded bg-amber-500/15 px-1 text-[10px] font-mono text-amber-600"
                >
                  {{ autoReconnectCountdownByTabId[tab.id] }}s
                </span>
                <span v-else-if="tab.status === 'connecting'" class="truncate text-[10px] text-muted-foreground">
                  连接中
                </span>
              </button>
              <button
                type="button"
                class="ml-0.5 inline-flex size-4 shrink-0 items-center justify-center rounded opacity-60 hover:bg-muted hover:opacity-100"
                title="关闭标签"
                @click.stop="closeTab(tab.id)"
              >
                <X class="size-3" />
              </button>
            </div>
            <Button
              type="button"
              variant="ghost"
              size="icon"
              class="size-7 shrink-0 text-muted-foreground hover:text-foreground"
              title="新建 SSH 标签页"
              aria-label="新建 SSH 标签页"
              @click="openNewTab"
            >
              <Plus class="size-3.5" />
            </Button>
          </div>

          <div
            v-if="errorText"
            class="shrink-0 border-b border-destructive/25 bg-destructive/10 px-3 py-2 text-xs text-destructive"
          >
            {{ errorText }}
          </div>

          <div v-if="showHostStats" class="shrink-0 border-b bg-muted/15 text-[11px]">
            <div class="flex min-h-8 flex-wrap items-center gap-1.5 px-3 py-1">
              <span class="inline-flex shrink-0 items-center gap-1 font-medium text-muted-foreground">
                <Server class="size-3" />
                {{ hostStats?.hostname || "主机资源" }}
              </span>
              <template v-if="hostStats">
                <button
                  type="button"
                  class="inline-flex shrink-0 items-center gap-1.5 rounded border px-1.5 py-0.5 font-mono tabular-nums transition-colors hover:border-primary/50"
                  :class="hostMetricClass(hostStats.cpu_percent, 75, 90)"
                  title="点击查看 Top 10 进程"
                  @click="openHostInspection('processes')"
                >
                  <span>CPU {{ hostStats.cpu_percent != null ? `${hostStats.cpu_percent.toFixed(1)}%` : "-" }}</span>
                  <span class="h-1.5 w-10 overflow-hidden rounded-full bg-background/70">
                    <span
                      class="block h-full rounded-full transition-all"
                      :class="hostProgressBarColor(hostStats.cpu_percent, 75, 90)"
                      :style="{ width: `${Math.min(100, Math.max(0, hostStats.cpu_percent ?? 0))}%` }"
                    />
                  </span>
                </button>
                <button
                  type="button"
                  class="inline-flex shrink-0 items-center gap-1.5 rounded border px-1.5 py-0.5 font-mono tabular-nums transition-colors hover:border-primary/50"
                  :class="hostMetricClass(hostStats.mem_percent, 80, 92)"
                  title="点击查看 Top 10 进程"
                  @click="openHostInspection('processes')"
                >
                  <span>
                    RAM {{ formatMemSummary(hostStats)
                    }}{{ hostStats.mem_percent != null ? ` (${hostStats.mem_percent.toFixed(0)}%)` : "" }}
                  </span>
                  <span class="h-1.5 w-10 overflow-hidden rounded-full bg-background/70">
                    <span
                      class="block h-full rounded-full transition-all"
                      :class="hostProgressBarColor(hostStats.mem_percent, 80, 92)"
                      :style="{ width: `${Math.min(100, Math.max(0, hostStats.mem_percent ?? 0))}%` }"
                    />
                  </span>
                </button>
                <span
                  class="inline-flex shrink-0 items-center gap-1.5 rounded border px-1.5 py-0.5 font-mono tabular-nums"
                  :class="hostMetricClass(hostStats.disk_percent, 80, 92)"
                >
                  <span>
                    Disk {{ hostStats.disk_mount }}
                    {{
                      hostStats.disk_used_gb != null && hostStats.disk_total_gb != null
                        ? `${hostStats.disk_used_gb.toFixed(1)}/${hostStats.disk_total_gb.toFixed(1)}G`
                        : "-"
                    }}
                  </span>
                  <span class="h-1.5 w-9 overflow-hidden rounded-full bg-background/70">
                    <span
                      class="block h-full rounded-full transition-all"
                      :class="hostProgressBarColor(hostStats.disk_percent, 80, 92)"
                      :style="{ width: `${Math.min(100, Math.max(0, hostStats.disk_percent ?? 0))}%` }"
                    />
                  </span>
                </span>
                <span v-if="hostStats.load_avg" class="shrink-0 rounded border bg-background px-1.5 py-0.5 font-mono tabular-nums">
                  Load {{ hostStats.load_avg }}
                </span>
                <span
                  v-if="hostStats.uptime_secs != null"
                  class="shrink-0 rounded border bg-background px-1.5 py-0.5 font-mono tabular-nums text-muted-foreground"
                >
                  Up {{ formatHostUptime(hostStats.uptime_secs) }}
                </span>
              </template>
              <span v-else-if="hostStatsLoading" class="text-muted-foreground">采集中...</span>
              <div class="ml-auto flex shrink-0 items-center gap-1">
                <Button
                  type="button"
                  variant="outline"
                  size="sm"
                  class="h-6 px-2 text-[11px]"
                  :class="{ 'border-primary bg-primary/10 text-primary': showHostInspection }"
                  title="查看 Top 10 进程与监听端口"
                  @click="openHostInspection()"
                >
                  进程/端口
                </Button>
                <Button
                  type="button"
                  variant="ghost"
                  size="icon"
                  class="size-6"
                  :class="hostStatsPaused ? 'text-amber-600 dark:text-amber-400' : ''"
                  :title="hostStatsPaused ? '继续自动采集' : '暂停自动采集'"
                  @click="toggleHostStatsPaused"
                >
                  <Play v-if="hostStatsPaused" class="size-3" />
                  <Pause v-else class="size-3" />
                </Button>
                <Button
                  type="button"
                  variant="ghost"
                  size="icon"
                  class="size-6"
                  title="立即刷新主机资源"
                  :disabled="hostStatsLoading"
                  @click="refreshHostStatsNow"
                >
                  <RefreshCw class="size-3" :class="{ 'animate-spin': hostStatsLoading }" />
                </Button>
                <Button
                  type="button"
                  variant="ghost"
                  size="icon"
                  class="size-6"
                  title="收起主机资源监控"
                  @click="toggleHostStats"
                >
                  <X class="size-3" />
                </Button>
              </div>
            </div>
            <div
              v-if="hostStatsError"
              class="flex items-center gap-2 border-t border-destructive/25 bg-destructive/10 px-3 py-1 text-[11px] text-destructive"
            >
              <span class="min-w-0 flex-1 truncate font-mono" :title="hostStatsError">{{ hostStatsError }}</span>
              <button
                type="button"
                class="inline-flex size-4 shrink-0 items-center justify-center rounded hover:bg-destructive/15"
                title="关闭报错提示"
                @click="hostStatsError = ''"
              >
                <X class="size-3" />
              </button>
            </div>
          </div>

          <div
            v-if="showHostInspection"
            class="flex max-h-56 shrink-0 flex-col overflow-hidden border-b bg-background/95 text-xs"
          >
            <div class="flex h-8 shrink-0 items-center gap-2 border-b bg-muted/20 px-3">
              <button
                type="button"
                class="rounded px-2 py-0.5 text-[11px] font-medium transition-colors"
                :class="
                  hostInspectionTab === 'processes'
                    ? 'bg-primary text-primary-foreground'
                    : 'text-muted-foreground hover:bg-accent hover:text-foreground'
                "
                @click="hostInspectionTab = 'processes'"
              >
                Top 进程{{ hostInspection ? ` (${hostInspection.processes.length})` : "" }}
              </button>
              <button
                type="button"
                class="rounded px-2 py-0.5 text-[11px] font-medium transition-colors"
                :class="
                  hostInspectionTab === 'ports'
                    ? 'bg-primary text-primary-foreground'
                    : 'text-muted-foreground hover:bg-accent hover:text-foreground'
                "
                @click="hostInspectionTab = 'ports'"
              >
                监听端口{{ hostInspection ? ` (${hostInspection.ports.length})` : "" }}
              </button>
              <span v-if="hostInspectionLoading" class="text-[11px] text-muted-foreground">刷新中...</span>
              <span v-else-if="hostInspectionError" class="truncate text-[11px] text-destructive" :title="hostInspectionError">
                {{ hostInspectionError }}
              </span>
              <div class="ml-auto flex items-center gap-1">
                <Button
                  type="button"
                  variant="ghost"
                  size="icon"
                  class="size-6"
                  title="刷新进程与端口"
                  :disabled="hostInspectionLoading"
                  @click="refreshHostInspection"
                >
                  <RefreshCw class="size-3" :class="{ 'animate-spin': hostInspectionLoading }" />
                </Button>
                <Button
                  type="button"
                  variant="ghost"
                  size="icon"
                  class="size-6"
                  title="收起巡检抽屉"
                  @click="showHostInspection = false"
                >
                  <X class="size-3" />
                </Button>
              </div>
            </div>
            <div class="min-h-0 flex-1 overflow-auto">
              <table v-if="hostInspectionTab === 'processes'" class="w-full border-collapse font-mono text-[11px]">
                <thead class="sticky top-0 bg-muted/40 text-left text-[10px] text-muted-foreground">
                  <tr>
                    <th class="px-2.5 py-1 font-medium">PID</th>
                    <th class="px-2 py-1 font-medium">USER</th>
                    <th class="px-2 py-1 text-right font-medium">CPU%</th>
                    <th class="px-2 py-1 text-right font-medium">MEM%</th>
                    <th class="px-2 py-1 text-right font-medium">RSS</th>
                    <th class="px-2.5 py-1 font-medium">COMMAND</th>
                  </tr>
                </thead>
                <tbody>
                  <tr
                    v-for="proc in hostInspection?.processes ?? []"
                    :key="proc.pid"
                    class="border-t border-border/50 hover:bg-muted/30"
                  >
                    <td class="px-2.5 py-1 tabular-nums text-muted-foreground">{{ proc.pid }}</td>
                    <td class="px-2 py-1">{{ proc.user }}</td>
                    <td
                      class="px-2 py-1 text-right tabular-nums"
                      :class="proc.cpu_percent >= 50 ? 'font-semibold text-amber-600 dark:text-amber-400' : ''"
                    >
                      {{ proc.cpu_percent.toFixed(1) }}%
                    </td>
                    <td class="px-2 py-1 text-right tabular-nums">{{ proc.mem_percent.toFixed(1) }}%</td>
                    <td class="px-2 py-1 text-right tabular-nums text-muted-foreground">
                      {{ proc.rss_mb >= 1024 ? `${(proc.rss_mb / 1024).toFixed(1)}G` : `${proc.rss_mb.toFixed(0)}M` }}
                    </td>
                    <td class="max-w-[360px] truncate px-2.5 py-1" :title="proc.command">{{ proc.command }}</td>
                  </tr>
                  <tr v-if="!hostInspectionLoading && (hostInspection?.processes.length ?? 0) === 0">
                    <td colspan="6" class="px-3 py-4 text-center font-sans text-muted-foreground">暂无进程数据</td>
                  </tr>
                </tbody>
              </table>
              <table v-else class="w-full border-collapse font-mono text-[11px]">
                <thead class="sticky top-0 bg-muted/40 text-left text-[10px] text-muted-foreground">
                  <tr>
                    <th class="px-2.5 py-1 font-medium">PROTO</th>
                    <th class="px-2.5 py-1 font-medium">LISTEN ADDRESS</th>
                    <th class="px-2.5 py-1 font-medium">PROCESS</th>
                  </tr>
                </thead>
                <tbody>
                  <tr
                    v-for="(port, idx) in hostInspection?.ports ?? []"
                    :key="`${port.proto}-${port.local_addr}-${idx}`"
                    class="border-t border-border/50 hover:bg-muted/30"
                  >
                    <td class="px-2.5 py-1 uppercase text-muted-foreground">{{ port.proto }}</td>
                    <td class="px-2.5 py-1 text-foreground">{{ port.local_addr }}</td>
                    <td class="px-2.5 py-1 text-muted-foreground">{{ port.process || "-" }}</td>
                  </tr>
                  <tr v-if="!hostInspectionLoading && (hostInspection?.ports.length ?? 0) === 0">
                    <td colspan="3" class="px-3 py-4 text-center font-sans text-muted-foreground">
                      暂无监听端口数据（非 root 用户可能受权限限制）
                    </td>
                  </tr>
                </tbody>
              </table>
            </div>
          </div>

          <SshDockerPanel
            v-if="showDockerPanel"
            :connection-id="connectionId"
            @terminal-command="submitTerminalCommand"
            @close="toggleDockerPanel"
          />

          <div v-if="showQuickBar" class="flex shrink-0 flex-col gap-1.5 border-b bg-muted/10 px-3 py-1.5">
            <div class="flex flex-wrap items-center gap-2">
              <span class="shrink-0 text-xs font-medium text-muted-foreground">Quick</span>
              <Button
                v-for="template in commandTemplates"
                :key="template.label"
                type="button"
                variant="outline"
                size="sm"
                class="h-7 px-2 font-mono text-xs"
                :disabled="status !== 'connected'"
                @click="useCommandTemplate(template)"
              >
                {{ template.label }}
              </Button>
              <Input
                v-model="favoriteCommandInput"
                class="h-7 min-w-[140px] max-w-[220px] font-mono text-xs"
                placeholder="收藏命令"
                @keydown.enter.prevent="addFavoriteCommand"
              />
              <Input
                v-model="favoriteLabelInput"
                class="h-7 w-24 text-xs"
                placeholder="显示名"
                @keydown.enter.prevent="addFavoriteCommand"
              />
              <Input
                v-model="favoriteGroupInput"
                class="h-7 w-24 text-xs"
                placeholder="分组"
                @keydown.enter.prevent="addFavoriteCommand"
              />
              <Button
                type="button"
                variant="outline"
                size="sm"
                class="h-7 px-2 text-xs"
                :disabled="!favoriteCommandInput.trim()"
                @click="addFavoriteCommand"
              >
                保存
              </Button>
              <Button
                type="button"
                variant="ghost"
                size="icon"
                class="size-7"
                title="导出收藏（跨机器）"
                aria-label="导出收藏"
                @click="exportFavoriteCommands"
              >
                <Download class="size-3.5" />
              </Button>
              <Button
                type="button"
                variant="ghost"
                size="icon"
                class="size-7"
                title="导入收藏"
                aria-label="导入收藏"
                @click="triggerFavoriteImport"
              >
                <Upload class="size-3.5" />
              </Button>
              <input
                ref="favoriteImportInput"
                type="file"
                accept="application/json,.json"
                class="hidden"
                @change="onFavoriteImportFile"
              />
            </div>
            <div
              v-for="group in favoriteCommandGroups"
              :key="group.group || '__ungrouped'"
              class="flex flex-wrap items-center gap-1.5"
            >
              <span class="shrink-0 text-[11px] font-medium text-muted-foreground">
                {{ group.group || "未分组" }}
              </span>
              <div
                v-for="favorite in group.items"
                :key="favorite.raw"
                class="flex h-7 max-w-[260px] items-center gap-1 rounded-md border bg-secondary px-1.5 text-xs"
              >
                <button
                  type="button"
                  class="min-w-0 truncate font-mono"
                  :title="favorite.command"
                  :disabled="status !== 'connected'"
                  @click="useCommandTemplate(favorite)"
                >
                  {{ favorite.label }}
                </button>
                <button
                  type="button"
                  class="inline-flex size-4 shrink-0 items-center justify-center rounded hover:bg-background/60"
                  title="重命名/分组"
                  @click.stop="renameFavoriteCommand(favorite)"
                >
                  <span class="text-[10px] leading-none">✎</span>
                </button>
                <button
                  type="button"
                  class="inline-flex size-4 shrink-0 items-center justify-center rounded hover:bg-background/60"
                  title="移除收藏"
                  @click.stop="removeFavoriteCommand(favorite)"
                >
                  <X class="size-3" />
                </button>
              </div>
            </div>
          </div>

          <div
            v-if="showCommandBar"
            class="flex min-h-10 shrink-0 flex-wrap items-center gap-2 border-b bg-muted/10 px-3 py-1.5"
          >
            <SearchableSelect
              :model-value="selectedCommandId"
              :options="commandTemplateIds"
              placeholder="选择运维命令"
              search-placeholder="筛选命令"
              empty-text="没有匹配命令"
              loading-text="加载中"
              :display-name="commandTemplateLabel"
              trigger-class="h-7 w-64 justify-between border bg-background px-2"
              content-class="w-80"
              @update:model-value="selectCommandTemplate"
            />

            <div
              v-if="selectedCommandIsParameterized"
              class="flex max-h-24 min-w-0 flex-1 flex-wrap items-center gap-1 overflow-y-auto rounded border bg-background px-2 py-1 font-mono text-xs"
            >
              <template v-for="(segment, index) in selectedCommandSegments" :key="index">
                <span
                  v-if="segment.kind === 'text'"
                  class="min-w-0 max-w-full whitespace-pre-wrap break-all text-muted-foreground"
                  >{{ segment.value }}</span
                >
                <Select
                  v-else-if="segment.parameter.kind === 'select'"
                  :model-value="commandParameterValues[segment.parameter.key] || ''"
                  @update:model-value="(value) => setCommandParameter(segment.parameter.key, String(value))"
                >
                  <SelectTrigger class="h-7 min-w-24 max-w-36 px-2 text-xs">
                    <SelectValue :placeholder="segment.parameter.label" />
                  </SelectTrigger>
                  <SelectContent>
                    <SelectItem
                      v-for="option in segment.parameter.options || []"
                      :key="option.value"
                      :value="option.value"
                    >
                      {{ option.label }}
                    </SelectItem>
                  </SelectContent>
                </Select>
                <Input
                  v-else
                  :model-value="commandParameterValues[segment.parameter.key] || ''"
                  :type="['integer', 'port'].includes(segment.parameter.kind) ? 'number' : 'text'"
                  :min="segment.parameter.kind === 'port' ? 1 : segment.parameter.min"
                  :max="segment.parameter.kind === 'port' ? 65535 : segment.parameter.max"
                  :placeholder="segment.parameter.placeholder || segment.parameter.label"
                  class="h-7 w-36 px-2 font-mono text-xs"
                  @update:model-value="(value) => setCommandParameter(segment.parameter.key, String(value))"
                  @keydown.enter.prevent="executeSelectedCommand"
                />
                <Button
                  v-if="segment.kind === 'parameter' && isLastOptionalConditionParameter(segment.parameter)"
                  type="button"
                  variant="ghost"
                  size="icon"
                  class="size-6 shrink-0 text-muted-foreground"
                  :title="`移除${segment.parameter.group ? '条件' : segment.parameter.label}`"
                  @click="removeOptionalCondition(sshCommandOptionalConditionKey(segment.parameter))"
                >
                  <X class="size-3" />
                </Button>
              </template>
              <DropdownMenu v-if="availableOptionalConditions.length">
                <DropdownMenuTrigger as-child>
                  <Button type="button" variant="outline" size="sm" class="h-7 shrink-0 gap-1 px-2 text-xs">
                    <Plus class="size-3" />
                    添加条件
                  </Button>
                </DropdownMenuTrigger>
                <DropdownMenuContent align="start" class="min-w-36">
                  <DropdownMenuItem
                    v-for="condition in availableOptionalConditions"
                    :key="condition.key"
                    @click="addOptionalCondition(condition.key)"
                  >
                    {{ condition.label }}
                  </DropdownMenuItem>
                </DropdownMenuContent>
              </DropdownMenu>
            </div>

            <Input
              v-else
              v-model="commandInput"
              class="h-7 min-w-[220px] flex-1 font-mono text-xs"
              placeholder="输入命令，↑↓ 翻历史"
              @keydown="onCommandInputKeydown"
            />
            <Input
              v-model="favoriteGroupInput"
              class="h-7 w-24 text-xs"
              placeholder="收藏分组"
              title="保存收藏时的分组"
            />
            <Button
              v-if="selectedCommandIsParameterized"
              type="button"
              variant="outline"
              size="icon"
              class="size-7"
              :disabled="!!selectedCommandError"
              title="保存当前参数命令"
              @click="saveSelectedCommandPreset"
            >
              <BookmarkPlus class="size-3.5" />
            </Button>
            <Button
              type="button"
              size="sm"
              class="h-7 gap-1.5"
              :disabled="
                status !== 'connected' ||
                (selectedCommandIsParameterized ? !!selectedCommandError : !commandInput.trim())
              "
              :title="selectedCommandError || undefined"
              @click="selectedCommandIsParameterized ? executeSelectedCommand() : submitTerminalCommand()"
            >
              <Play class="size-3.5" />
              执行
            </Button>
            <span v-if="selectedCommandError" class="text-xs text-destructive">{{ selectedCommandError }}</span>
          </div>

          <div v-if="showTunnels" class="shrink-0 border-b bg-muted/20 px-3 py-2">
            <div class="flex flex-wrap items-center gap-2">
              <span class="shrink-0 text-xs font-medium">Tunnel</span>
              <Input v-model="tunnelLocalHost" class="h-7 w-28 font-mono text-xs" />
              <span class="text-xs text-muted-foreground">:</span>
              <Input
                v-model="tunnelLocalPort"
                class="h-7 w-24 font-mono text-xs"
                placeholder="auto"
                @keydown.enter.prevent="startTunnel"
              />
              <span class="text-xs text-muted-foreground">-></span>
              <Input
                v-model="tunnelRemoteHost"
                class="h-7 w-36 font-mono text-xs"
                placeholder="remote host"
                @keydown.enter.prevent="startTunnel"
              />
              <span class="text-xs text-muted-foreground">:</span>
              <Input
                v-model="tunnelRemotePort"
                class="h-7 w-24 font-mono text-xs"
                placeholder="remote port"
                @keydown.enter.prevent="startTunnel"
              />
              <Button
                type="button"
                variant="ghost"
                size="icon"
                class="size-7"
                :disabled="!tunnelTarget"
                title="Use current connection target"
                aria-label="Use current connection target"
                @click="applyCurrentConnectionTarget"
              >
                <Target class="size-3.5" />
              </Button>
              <Button
                type="button"
                variant="ghost"
                size="icon"
                class="size-7"
                :disabled="probingTunnelId === '__form' || !tunnelRemoteHost.trim() || !tunnelRemotePort.trim()"
                title="Probe target"
                aria-label="Probe target"
                @click="probeCurrentTunnelTarget"
              >
                <Loader2 v-if="probingTunnelId === '__form'" class="size-3.5 animate-spin" />
                <Activity v-else class="size-3.5" />
              </Button>
              <Input
                v-model="tunnelAlias"
                class="h-7 w-28 text-xs"
                placeholder="备注名（选填）"
                @keydown.enter.prevent="saveCurrentTunnelProfile"
              />
              <Button
                type="button"
                variant="outline"
                size="sm"
                class="h-7 gap-1 px-2 text-xs"
                :disabled="!tunnelRemoteHost.trim() || !tunnelRemotePort.trim()"
                title="保存为当前主机常用隧道"
                @click="saveCurrentTunnelProfile"
              >
                <BookmarkPlus class="size-3.5" />
                收藏
              </Button>
              <Button
                type="button"
                size="sm"
                class="h-7 gap-1.5"
                :disabled="tunnelStarting || !tunnelRemoteHost.trim() || !tunnelRemotePort.trim()"
                @click="startTunnel"
              >
                <Loader2 v-if="tunnelStarting" class="size-3.5 animate-spin" />
                <Play v-else class="size-3.5" />
                Start
              </Button>
              <Button
                type="button"
                variant="ghost"
                size="icon"
                class="size-7"
                :disabled="tunnelLoading"
                title="Refresh tunnels"
                aria-label="Refresh tunnels"
                @click="loadTunnels"
              >
                <RefreshCw class="size-3.5" :class="{ 'animate-spin': tunnelLoading }" />
              </Button>
              <span
                v-if="formProbe"
                class="inline-flex h-7 items-center rounded border px-2 text-xs"
                :class="probeStatusClass(formProbe)"
                :title="formProbe.message"
              >
                {{ probeStatusText(formProbe) }}
              </span>
            </div>
            <div v-if="savedTunnels.length" class="mt-2 flex flex-wrap items-center gap-1.5">
              <span class="text-[11px] font-medium text-muted-foreground">本机常用</span>
              <Button
                type="button"
                variant="outline"
                size="sm"
                class="h-6 gap-1 px-2 text-[11px]"
                :disabled="startingAllSavedTunnels || tunnelStarting"
                @click="startAllSavedTunnels"
              >
                <Loader2 v-if="startingAllSavedTunnels" class="size-3 animate-spin" />
                <Play v-else class="size-3" />
                一键全开
              </Button>
              <div
                v-for="item in savedTunnels"
                :key="item.id"
                class="inline-flex items-center gap-1 rounded border bg-background px-1.5 py-0.5 text-[11px]"
                :class="isSavedTunnelRunning(item) ? 'border-emerald-500/40 bg-emerald-500/5' : ''"
              >
                <span
                  class="size-1.5 rounded-full"
                  :class="isSavedTunnelRunning(item) ? 'bg-emerald-500' : 'bg-muted-foreground/40'"
                />
                <span class="font-medium">{{ item.label }}</span>
                <span class="font-mono text-[10px] text-muted-foreground">
                  {{ item.localPort || "auto" }}->{{ item.remoteHost }}:{{ item.remotePort }}
                </span>
                <button
                  type="button"
                  class="inline-flex size-4 items-center justify-center rounded text-primary hover:bg-accent disabled:opacity-40"
                  :disabled="tunnelStarting || isSavedTunnelRunning(item)"
                  :title="isSavedTunnelRunning(item) ? '运行中' : '一键启动此隧道'"
                  @click="startSavedTunnelProfile(item)"
                >
                  <Play class="size-2.5" />
                </button>
                <button
                  type="button"
                  class="inline-flex size-4 items-center justify-center rounded text-muted-foreground hover:bg-accent hover:text-destructive"
                  title="删除收藏隧道"
                  @click="deleteSavedTunnelProfile(item.id)"
                >
                  <X class="size-2.5" />
                </button>
              </div>
            </div>
            <div class="mt-2 flex flex-wrap items-center gap-1.5">
              <span class="text-[11px] text-muted-foreground">预设</span>
              <Button
                v-for="preset in tunnelPresets"
                :key="preset.label"
                type="button"
                variant="outline"
                size="sm"
                class="h-7 px-2 text-xs"
                @click="applyTunnelPreset(preset)"
              >
                {{ preset.label }}
              </Button>
              <template v-if="recentTunnelPresets.length">
                <span class="ml-1 text-[11px] text-muted-foreground">最近</span>
                <Button
                  v-for="preset in recentTunnelPresets"
                  :key="`recent-${preset.localPort}-${preset.remotePort}`"
                  type="button"
                  variant="secondary"
                  size="sm"
                  class="h-7 px-2 text-xs"
                  @click="applyTunnelPreset(preset)"
                >
                  {{ preset.localPort ? `${preset.localPort}->` : "" }}{{ preset.remotePort }}
                </Button>
              </template>
            </div>
            <div v-if="tunnelError" class="mt-1 text-xs text-destructive">{{ tunnelError }}</div>
            <div v-if="tunnels.length" class="mt-2 flex flex-wrap gap-2">
              <div
                v-for="tunnel in tunnels"
                :key="tunnel.tunnel_id"
                class="inline-flex max-w-full items-center gap-1.5 rounded border px-2 py-1 text-xs"
                :class="
                  lastStartedTunnelId === tunnel.tunnel_id ? 'border-emerald-500/50 bg-emerald-500/5' : 'bg-background'
                "
              >
                <span class="truncate font-mono">{{ tunnel.local_host }}:{{ tunnel.local_port }}</span>
                <span class="text-muted-foreground">-></span>
                <span class="truncate font-mono">{{ tunnel.remote_host }}:{{ tunnel.remote_port }}</span>
                <span class="shrink-0 text-muted-foreground">{{ formatTunnelAge(tunnel.started_at_ms) }}</span>
                <span
                  v-if="probeByTunnelId[tunnel.tunnel_id]"
                  class="shrink-0 rounded border px-1.5 py-0.5"
                  :class="probeStatusClass(probeByTunnelId[tunnel.tunnel_id])"
                  :title="probeByTunnelId[tunnel.tunnel_id].message"
                >
                  {{ probeStatusText(probeByTunnelId[tunnel.tunnel_id]) }}
                </span>
                <Button
                  type="button"
                  variant="ghost"
                  size="icon"
                  class="size-6"
                  title="Probe target"
                  aria-label="Probe target"
                  :disabled="probingTunnelId === tunnel.tunnel_id"
                  @click="probeTunnel(tunnel)"
                >
                  <Loader2 v-if="probingTunnelId === tunnel.tunnel_id" class="size-3 animate-spin" />
                  <Activity v-else class="size-3" />
                </Button>
                <Button
                  type="button"
                  variant="ghost"
                  size="icon"
                  class="size-6"
                  :class="{ 'text-emerald-600': copiedTunnelId === tunnel.tunnel_id }"
                  :title="copiedTunnelId === tunnel.tunnel_id ? 'Copied' : 'Copy local endpoint'"
                  :aria-label="copiedTunnelId === tunnel.tunnel_id ? 'Copied' : 'Copy local endpoint'"
                  @click="copyTunnelEndpoint(tunnel)"
                >
                  <Check v-if="copiedTunnelId === tunnel.tunnel_id" class="size-3" />
                  <Copy v-else class="size-3" />
                </Button>
                <Button
                  type="button"
                  variant="ghost"
                  size="icon"
                  class="size-6 text-destructive"
                  title="Stop tunnel"
                  aria-label="Stop tunnel"
                  :disabled="stoppingTunnelId === tunnel.tunnel_id"
                  @click="stopTunnel(tunnel)"
                >
                  <Loader2 v-if="stoppingTunnelId === tunnel.tunnel_id" class="size-3 animate-spin" />
                  <Trash2 v-else class="size-3" />
                </Button>
              </div>
            </div>
          </div>

          <div v-if="broadcastInput" class="shrink-0 border-b bg-amber-500/10 px-3 py-1 text-[11px] text-amber-800 dark:text-amber-300">
            广播已开：键盘和命令会发到全部 {{ connectedTabCount }} 个已连接标签
          </div>
          <Splitpanes v-if="splitOn" class="ssh-terminal-splitpanes min-h-0 flex-1" @resized="fitPanes">
            <Pane :size="50" :min-size="20" class="min-h-0">
              <SshXtermView
                ref="primaryPane"
                :tab="activeTab"
                :is-dark="isDark"
                :font-size="terminalFontSize"
                :font-family="terminalFontFamily"
                :copy-on-select="copyOnSelect"
                :theme-id="terminalThemeId"
                :cursor-style="cursorStyle"
                :cursor-blink="cursorBlink"
                :right-click-mode="rightClickMode"
                :log-highlight="logHighlight"
                :auto-reconnect-countdown="activeTab ? (autoReconnectCountdownByTabId[activeTab.id] ?? null) : null"
                @data="sendInput"
                @resize="(cols, rows) => handlePaneResize(activeTab?.id, cols, rows)"
                @clear="clearTerminal"
                @focus="focusedPane = 'primary'"
                @reconnect="reconnectTab(activeTab?.id)"
                @zoom="adjustTerminalFontSize"
                @cwd-change="(path) => handleTabCwdChange(activeTab?.id, path)"
                @open-command-palette="commandPaletteOpen = true"
                @sync-sftp="syncSftpToTerminalCwd"
                @export-log="exportTerminalLog"
                @new-tab="openNewTab"
                @cancel-auto-reconnect="cancelAutoReconnectForTab(activeTab?.id)"
              />
            </Pane>
            <Pane :size="50" :min-size="20" class="min-h-0">
              <div class="flex h-full min-h-0 flex-col border-l">
                <div class="flex h-7 shrink-0 items-center gap-2 border-b bg-muted/20 px-2">
                  <span class="text-[11px] text-muted-foreground">右侧</span>
                  <select
                    class="h-5 min-w-0 flex-1 rounded border bg-background px-1 text-[11px]"
                    :value="splitTabId ?? ''"
                    @change="splitTabId = ($event.target as HTMLSelectElement).value || null"
                  >
                    <option v-for="tab in splitTabChoices" :key="tab.id" :value="tab.id">{{ tab.title }}</option>
                  </select>
                </div>
                <SshXtermView
                  ref="splitPane"
                  class="min-h-0 flex-1"
                  :tab="splitTab"
                  :is-dark="isDark"
                  :font-size="terminalFontSize"
                  :font-family="terminalFontFamily"
                  :copy-on-select="copyOnSelect"
                  :theme-id="terminalThemeId"
                  :cursor-style="cursorStyle"
                  :cursor-blink="cursorBlink"
                  :right-click-mode="rightClickMode"
                :log-highlight="logHighlight"
                  :auto-reconnect-countdown="splitTab ? (autoReconnectCountdownByTabId[splitTab.id] ?? null) : null"
                  @data="sendInput"
                  @resize="(cols, rows) => handlePaneResize(splitTab?.id, cols, rows)"
                  @clear="clearTerminal"
                  @focus="focusedPane = 'split'"
                  @reconnect="reconnectTab(splitTab?.id)"
                  @zoom="adjustTerminalFontSize"
                  @cwd-change="(path) => handleTabCwdChange(splitTab?.id, path)"
                  @open-command-palette="commandPaletteOpen = true"
                  @sync-sftp="syncSftpToTerminalCwd"
                  @export-log="exportTerminalLog"
                  @new-tab="openNewTab"
                  @cancel-auto-reconnect="cancelAutoReconnectForTab(splitTab?.id)"
                />
              </div>
            </Pane>
          </Splitpanes>
          <SshXtermView
            v-else
            ref="primaryPane"
            class="min-h-0 flex-1"
            :tab="activeTab"
            :is-dark="isDark"
            :font-size="terminalFontSize"
            :font-family="terminalFontFamily"
            :copy-on-select="copyOnSelect"
            :theme-id="terminalThemeId"
            :cursor-style="cursorStyle"
            :cursor-blink="cursorBlink"
            :right-click-mode="rightClickMode"
            :log-highlight="logHighlight"
            :auto-reconnect-countdown="activeTab ? (autoReconnectCountdownByTabId[activeTab.id] ?? null) : null"
            @data="sendInput"
            @resize="(cols, rows) => handlePaneResize(activeTab?.id, cols, rows)"
            @clear="clearTerminal"
            @focus="focusedPane = 'primary'"
            @reconnect="reconnectTab(activeTab?.id)"
            @zoom="adjustTerminalFontSize"
            @cwd-change="(path) => handleTabCwdChange(activeTab?.id, path)"
            @open-command-palette="commandPaletteOpen = true"
            @sync-sftp="syncSftpToTerminalCwd"
            @export-log="exportTerminalLog"
            @new-tab="openNewTab"
            @cancel-auto-reconnect="cancelAutoReconnectForTab(activeTab?.id)"
          />

          <!-- 24px Bottom Terminal Status Bar -->
          <div
            class="flex h-6 shrink-0 items-center gap-2 border-t bg-muted/20 px-2.5 text-[11px] text-muted-foreground select-none"
          >
            <span class="font-mono tabular-nums" title="当前会话连接时长">时长 {{ focusedSessionDuration }}</span>
            <span class="text-border">|</span>
            <span class="font-mono tabular-nums" title="当前终端列数与行数">{{ focusedDimensionsLabel }}</span>
            <span
              v-if="broadcastInput"
              class="rounded bg-amber-500/15 px-1.5 py-0.2 font-medium text-amber-600 dark:text-amber-400"
            >
              广播中 ({{ connectedTabCount }})
            </span>
            <span
              v-if="autoReconnect"
              class="rounded bg-emerald-500/10 px-1.5 py-0.2 text-emerald-600 dark:text-emerald-400"
              title="异常断线将自动重连"
            >
              自动重连
            </span>
            <button
              type="button"
              class="rounded px-1.5 py-0.2 transition-colors"
              :class="
                logHighlight
                  ? 'bg-sky-500/15 font-medium text-sky-600 dark:text-sky-400'
                  : 'hover:bg-accent hover:text-foreground'
              "
              title="切换终端日志关键词高亮 (ERROR/WARN/INFO/IP)"
              @click="toggleLogHighlight"
            >
              高亮{{ logHighlight ? "开" : "" }}
            </button>

            <div class="ml-auto flex items-center gap-1.5">
              <div class="inline-flex items-center rounded border bg-background/80">
                <button
                  type="button"
                  class="inline-flex h-4 w-4 items-center justify-center hover:bg-accent hover:text-foreground"
                  title="缩小字号 (Ctrl+-)"
                  @click="adjustTerminalFontSize(-1)"
                >
                  <Minus class="size-2.5" />
                </button>
                <button
                  type="button"
                  class="px-1 font-mono text-[10px] tabular-nums hover:text-foreground"
                  title="点击恢复默认字号 (Ctrl+0)"
                  @click="adjustTerminalFontSize(0)"
                >
                  {{ terminalFontSize }}px
                </button>
                <button
                  type="button"
                  class="inline-flex h-4 w-4 items-center justify-center hover:bg-accent hover:text-foreground"
                  title="放大字号 (Ctrl+=)"
                  @click="adjustTerminalFontSize(1)"
                >
                  <Plus class="size-2.5" />
                </button>
              </div>
              <span class="hidden truncate text-[10px] sm:inline" :title="`当前配色: ${activeThemeLabel}`">
                {{ activeThemeLabel }}
              </span>
              <span class="hidden text-border sm:inline">|</span>
              <button
                type="button"
                class="inline-flex items-center gap-1 rounded px-1 hover:bg-accent hover:text-foreground"
                title="打开快捷命令浮窗 (Ctrl+Shift+P)"
                @click="commandPaletteOpen = true"
              >
                <Command class="size-3" />
                <span>命令</span>
              </button>
              <button
                type="button"
                class="inline-flex items-center gap-1 rounded px-1 hover:bg-accent hover:text-foreground"
                :class="{ 'bg-accent text-foreground': focusedXterm?.isFindOpen() }"
                title="在终端输出中查找 (Ctrl+F)"
                @click="focusedXterm?.isFindOpen() ? focusedXterm.closeFind() : focusedXterm?.openFind()"
              >
                <Search class="size-3" />
                <span>查找</span>
              </button>
            </div>
          </div>
        </div>
      </Pane>

      <Pane v-if="showFiles" :size="sshWorkspaceSizes[1]" :min-size="16" class="min-w-0">
        <div class="h-full min-h-0 overflow-hidden border-l">
          <SftpBrowser
            :connection-id="props.connectionId"
            :path-target="effectiveSftpPathTarget"
            @terminal-command="submitTerminalCommand"
            @command-template="prefillCommandTemplate"
          />
        </div>
      </Pane>
    </Splitpanes>

    <!-- Shell Tab Context Menu -->
    <div
      v-if="tabMenuOpen && tabMenuTabId"
      class="fixed z-50 min-w-[148px] rounded-md border bg-popover p-1 text-xs text-popover-foreground shadow-lg"
      :style="{ left: `${tabMenuX}px`, top: `${tabMenuY}px` }"
      @click.stop
    >
      <button
        type="button"
        class="flex w-full items-center gap-2 rounded px-2 py-1.5 text-left hover:bg-accent"
        @click="
          startRenameTab(
            tabMenuTabId,
            tabs.find((t) => t.id === tabMenuTabId)?.title || 'Shell',
          )
        "
      >
        重命名标签
      </button>
      <button
        type="button"
        class="flex w-full items-center gap-2 rounded px-2 py-1.5 text-left hover:bg-accent"
        @click="closeTabContextMenu(); openNewTab()"
      >
        新建标签页
      </button>
      <button
        type="button"
        class="flex w-full items-center gap-2 rounded px-2 py-1.5 text-left hover:bg-accent"
        @click="closeTabContextMenu(); reconnectTab(tabMenuTabId)"
      >
        重新连接此标签
      </button>
      <div class="my-1 border-t" />
      <button
        type="button"
        class="flex w-full items-center gap-2 rounded px-2 py-1.5 text-left hover:bg-accent disabled:opacity-40"
        :disabled="tabs.length <= 1"
        @click="closeOtherShellTabs(tabMenuTabId)"
      >
        关闭其他标签
      </button>
      <button
        type="button"
        class="flex w-full items-center gap-2 rounded px-2 py-1.5 text-left text-destructive hover:bg-accent"
        @click="closeTabContextMenu(); closeTab(tabMenuTabId)"
      >
        关闭此标签
      </button>
    </div>

    <SshQuickCommandPalette
      v-model:open="commandPaletteOpen"
      :favorites="favoriteCommands"
      :templates="paletteTemplates"
      @run-command="handlePaletteRunCommand"
      @select-template="handlePaletteSelectTemplate"
    />
  </div>
</template>

<style scoped>
.ssh-workspace-splitpanes :deep(.splitpanes--vertical > .splitpanes__splitter) {
  width: 5px !important;
  border-left: 0;
  background: var(--border);
  cursor: col-resize;
}

.ssh-workspace-splitpanes :deep(.splitpanes__splitter:hover),
.ssh-workspace-splitpanes :deep(.splitpanes__splitter:active),
.ssh-terminal-splitpanes :deep(.splitpanes__splitter:hover),
.ssh-terminal-splitpanes :deep(.splitpanes__splitter:active) {
  background: var(--primary) !important;
}

.ssh-terminal-splitpanes :deep(.splitpanes--vertical > .splitpanes__splitter) {
  width: 5px !important;
  border-left: 0;
  background: var(--border);
  cursor: col-resize;
}

.ssh-terminal-viewport {
  background: var(--background);
  box-sizing: border-box;
  /* padding must live on .xterm: FitAddon only subtracts terminal element padding */
  padding: 0;
  overflow: hidden;
}

.ssh-terminal-viewport :deep(.xterm) {
  height: 100%;
  width: 100%;
  box-sizing: border-box;
  padding: 8px 8px 10px;
}

.ssh-terminal-viewport :deep(.xterm-viewport) {
  background: transparent;
}
</style>
