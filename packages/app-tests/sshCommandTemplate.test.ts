import assert from "node:assert/strict";
import test from "node:test";
import {
  listSshCommandOptionalConditions,
  renderSshCommandTemplate,
  splitSshCommandTemplate,
  sshCommandTemplateError,
  visibleSshCommandTemplateSegments,
  type SshCommandTemplate,
} from "../../apps/desktop/src/lib/sshCommandTemplate";

const firewallTemplate: SshCommandTemplate = {
  label: "UFW 端口规则",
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
    { key: "source", label: "来源 IPv4/CIDR", kind: "ipv4", optional: true, prefix: " from " },
    { key: "port", label: "端口", kind: "port" },
    {
      key: "protocol",
      label: "协议",
      kind: "select",
      options: [
        { label: "TCP", value: "tcp" },
        { label: "UDP", value: "udp" },
      ],
    },
  ],
};

test("renders validated firewall parameters", () => {
  assert.equal(
    renderSshCommandTemplate(firewallTemplate, { action: "allow", port: "8080", protocol: "tcp" }),
    "sudo ufw allow to any port 8080 proto tcp",
  );
  assert.equal(
    renderSshCommandTemplate(firewallTemplate, {
      action: "delete allow",
      source: "10.0.0.0/8",
      port: "8080",
      protocol: "tcp",
    }),
    "sudo ufw delete allow from 10.0.0.0/8 to any port 8080 proto tcp",
  );
});

test("rejects invalid ports and protocols", () => {
  assert.equal(
    sshCommandTemplateError(firewallTemplate, { action: "allow", port: "70000", protocol: "tcp" }),
    "端口必须是 1-65535",
  );
  assert.equal(
    sshCommandTemplateError(firewallTemplate, { action: "allow", port: "53", protocol: "icmp" }),
    "协议无效",
  );
});

test("quotes free-text parameters", () => {
  const template: SshCommandTemplate = {
    label: "进程筛选",
    command: "ps aux | grep {keyword}",
    parameters: [{ key: "keyword", label: "关键字", kind: "text", quote: true }],
  };
  assert.equal(renderSshCommandTemplate(template, { keyword: "worker's job" }), "ps aux | grep 'worker'\\''s job'");
});

test("quotes text parameters by default", () => {
  const template: SshCommandTemplate = {
    label: "按名称查找",
    command: "find {path} -type {entry_type} -name {name}",
    parameters: [
      { key: "path", label: "路径", kind: "text" },
      {
        key: "entry_type",
        label: "类型",
        kind: "select",
        options: [
          { label: "文件", value: "f" },
          { label: "目录", value: "d" },
        ],
      },
      { key: "name", label: "名称", kind: "text" },
    ],
  };

  assert.equal(
    renderSshCommandTemplate(template, { path: "/var/app logs", entry_type: "f", name: "*.log" }),
    "find '/var/app logs' -type f -name '*.log'",
  );
});

test("omits unused optional command fragments", () => {
  const template: SshCommandTemplate = {
    label: "查找文件",
    command: "find {path}",
    parameters: [
      { key: "path", label: "路径", kind: "text" },
      {
        key: "entry_type",
        label: "类型",
        kind: "select",
        optional: true,
        prefix: " -type ",
        options: [
          { label: "文件", value: "f" },
          { label: "目录", value: "d" },
        ],
      },
      { key: "name", label: "名称", kind: "text", optional: true, prefix: " -name " },
    ],
  };

  assert.equal(renderSshCommandTemplate(template, { path: "/var/log" }), "find '/var/log'");
  assert.equal(
    renderSshCommandTemplate(template, { path: "/var/log", entry_type: "f", name: "*.log" }),
    "find '/var/log' -type f -name '*.log'",
  );
  assert.deepEqual(
    splitSshCommandTemplate(template).map((segment) =>
      segment.kind === "text" ? segment.value : `[${segment.parameter.key}]`,
    ),
    ["find ", "[path]", " -type ", "[entry_type]", " -name ", "[name]"],
  );
});

test("requires every value in an activated optional group", () => {
  const template: SshCommandTemplate = {
    label: "按大小查找",
    command: "find {path}",
    parameters: [
      { key: "path", label: "路径", kind: "text" },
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
      { key: "size", label: "大小", kind: "integer", min: 1, optional: true, group: "size" },
      {
        key: "unit",
        label: "单位",
        kind: "select",
        optional: true,
        group: "size",
        options: [
          { label: "MB", value: "M" },
          { label: "GB", value: "G" },
        ],
      },
    ],
  };

  assert.equal(sshCommandTemplateError(template, { path: "/var", comparison: "+" }), "大小不能为空");
  assert.equal(
    renderSshCommandTemplate(template, { path: "/var", comparison: "+", size: "100", unit: "M" }),
    "find '/var' -size +100M",
  );
});

test("groups optional parameters into addable conditions and hides unused fragments", () => {
  const template: SshCommandTemplate = {
    label: "查找文件",
    command: "find {path}",
    parameters: [
      { key: "path", label: "路径", kind: "text" },
      { key: "entry_type", label: "类型", kind: "select", optional: true, prefix: " -type " },
      { key: "comparison", label: "大小关系", kind: "select", optional: true, group: "size", prefix: " -size " },
      { key: "size", label: "大小", kind: "integer", optional: true, group: "size" },
      { key: "unit", label: "单位", kind: "select", optional: true, group: "size" },
    ],
  };

  assert.deepEqual(listSshCommandOptionalConditions(template), [
    { key: "parameter:entry_type", label: "类型", parameterKeys: ["entry_type"] },
    { key: "group:size", label: "大小", parameterKeys: ["comparison", "size", "unit"] },
  ]);
  assert.deepEqual(
    visibleSshCommandTemplateSegments(template, new Set()).map((segment) =>
      segment.kind === "text" ? segment.value : `[${segment.parameter.key}]`,
    ),
    ["find ", "[path]"],
  );
  assert.deepEqual(
    visibleSshCommandTemplateSegments(template, new Set(["group:size"])).map((segment) =>
      segment.kind === "text" ? segment.value : `[${segment.parameter.key}]`,
    ),
    ["find ", "[path]", " -size ", "[comparison]", "[size]", "[unit]"],
  );
  assert.equal(sshCommandTemplateError(template, { path: "/var" }, new Set(["group:size"])), "大小关系不能为空");
});

test("validates required integer parameters", () => {
  const template: SshCommandTemplate = {
    label: "服务日志",
    command: "journalctl -u {service} -n {lines} --no-pager",
    parameters: [
      { key: "service", label: "服务", kind: "service" },
      { key: "lines", label: "行数", kind: "integer", min: 1 },
    ],
  };

  assert.equal(
    sshCommandTemplateError(template, { service: "nginx.service", lines: "0" }),
    "行数必须是大于等于 1 的整数",
  );
  assert.equal(
    renderSshCommandTemplate(template, { service: "nginx.service", lines: "200" }),
    "journalctl -u nginx.service -n 200 --no-pager",
  );
});

test("validates IPv4 and CIDR firewall sources", () => {
  const template: SshCommandTemplate = {
    label: "按来源放行端口",
    command: "sudo ufw allow from {source} to any port {port} proto {protocol}",
    parameters: [
      { key: "source", label: "来源 IPv4/CIDR", kind: "ipv4" },
      { key: "port", label: "端口", kind: "port" },
      {
        key: "protocol",
        label: "协议",
        kind: "select",
        options: [
          { label: "TCP", value: "tcp" },
          { label: "UDP", value: "udp" },
        ],
      },
    ],
  };

  assert.equal(
    sshCommandTemplateError(template, { source: "192.168.1.256", port: "22", protocol: "tcp" }),
    "来源 IPv4/CIDR格式不正确",
  );
  assert.equal(
    renderSshCommandTemplate(template, { source: "192.168.1.0/24", port: "22", protocol: "tcp" }),
    "sudo ufw allow from 192.168.1.0/24 to any port 22 proto tcp",
  );
});

test("splits fixed command text around parameters in execution order", () => {
  const template: SshCommandTemplate = {
    label: "查找文件",
    command: "find {path} -type {entry_type} -name {name}",
    parameters: [
      { key: "path", label: "路径", kind: "text" },
      { key: "entry_type", label: "类型", kind: "select" },
      { key: "name", label: "名称", kind: "text" },
    ],
  };

  assert.deepEqual(
    splitSshCommandTemplate(template).map((segment) =>
      segment.kind === "text" ? segment.value : `[${segment.parameter.key}]`,
    ),
    ["find ", "[path]", " -type ", "[entry_type]", " -name ", "[name]"],
  );
});

test("does not parse Docker format braces as parameters", () => {
  const template: SshCommandTemplate = {
    label: "容器列表",
    command: "docker ps --format 'table {{.Names}}\\t{{.Status}}\\t{{.Ports}}'",
  };

  assert.equal(renderSshCommandTemplate(template, {}), template.command);
  assert.deepEqual(splitSshCommandTemplate(template), [{ kind: "text", value: template.command }]);
});

test("renders Firewalld rich rules without altering their quotes", () => {
  const template: SshCommandTemplate = {
    label: "Firewalld 端口规则",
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
      {
        key: "source",
        label: "来源 IPv4/CIDR",
        kind: "ipv4",
        optional: true,
        prefix: ' source address="',
        suffix: '"',
      },
      { key: "port", label: "端口", kind: "port" },
      {
        key: "protocol",
        label: "协议",
        kind: "select",
        options: [
          { label: "TCP", value: "tcp" },
          { label: "UDP", value: "udp" },
        ],
      },
    ],
  };

  assert.equal(
    renderSshCommandTemplate(template, {
      action: "--add-rich-rule",
      source: "10.0.0.8",
      port: "8080",
      protocol: "tcp",
    }),
    'sudo firewall-cmd --permanent --add-rich-rule=\'rule family="ipv4" source address="10.0.0.8" port port="8080" protocol="tcp" accept\' && sudo firewall-cmd --reload',
  );
});
