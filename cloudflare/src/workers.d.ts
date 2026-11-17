// [LAYER: INFRASTRUCTURE]
// Ambient Cloudflare Workers Runtime Types (matches @cloudflare/workers-types)

interface D1PreparedStatement {
  bind(...values: unknown[]): D1PreparedStatement;
  first<T = Record<string, unknown>>(colName?: string): Promise<T | null>;
  run<T = Record<string, unknown>>(): Promise<{ success: boolean; meta?: { changes?: number } }>;
  all<T = Record<string, unknown>>(): Promise<{ results?: T[]; success: boolean }>;
}

interface D1Database {
  prepare(query: string): D1PreparedStatement;
  batch<T = unknown>(statements: D1PreparedStatement[]): Promise<T[]>;
}

interface R2ObjectBody {
  body: ReadableStream<Uint8Array>;
  httpEtag?: string;
  text(): Promise<string>;
  json<T = unknown>(): Promise<T>;
}

interface R2Bucket {
  get(key: string): Promise<R2ObjectBody | null>;
  put(key: string, value: ReadableStream | ArrayBuffer | ArrayBufferView | string): Promise<unknown>;
}

interface KVNamespace {
  get(key: string): Promise<string | null>;
  put(key: string, value: string, options?: { expirationTtl?: number }): Promise<void>;
  delete(key: string): Promise<void>;
}

interface Queue<Body = unknown> {
  send(message: Body): Promise<void>;
}

interface Message<Body = unknown> {
  readonly id: string;
  readonly timestamp: Date;
  readonly body: Body;
  readonly attempts?: number;
  ack(): void;
  retry(options?: { delaySeconds?: number }): void;
}

interface MessageBatch<Body = unknown> {
  readonly queue: string;
  readonly messages: Message<Body>[];
}

interface ScheduledEvent {
  readonly scheduledTime: number;
  readonly cron: string;
}

interface DurableObjectStub {
  fetch(input: RequestInfo | URL, init?: RequestInit): Promise<Response>;
}

interface DurableObjectId {
  toString(): string;
}

interface DurableObjectNamespace {
  idFromName(name: string): DurableObjectId;
  get(id: DurableObjectId): DurableObjectStub;
}

interface SqlStorageCursor<T = Record<string, unknown>> {
  one(): T;
  toArray(): T[];
}

interface SqlStorage {
  exec<T = Record<string, unknown>>(query: string, ...bindings: unknown[]): SqlStorageCursor<T>;
}

interface DurableObjectStorage {
  sql: SqlStorage;
  get<T = unknown>(key: string): Promise<T | undefined>;
  put<T = unknown>(key: string, value: T): Promise<void>;
  delete(key: string): Promise<boolean>;
  list<T = unknown>(options?: { prefix?: string }): Promise<Map<string, T>>;
}

interface ContainerTcpPort {
  fetch(input: RequestInfo | URL, init?: RequestInit): Promise<Response>;
}

interface ContainerControl {
  readonly running: boolean;
  start(options?: {
    enableInternet?: boolean;
    env?: Record<string, string>;
    entrypoint?: string[];
  }): void | Promise<void>;
  getTcpPort(port: number): ContainerTcpPort;
  fetch?(request: Request): Promise<Response>;
}

interface DurableObjectState {
  storage: DurableObjectStorage;
  container?: ContainerControl;
  waitUntil(promise: Promise<unknown>): void;
  acceptWebSocket(ws: WebSocket, tags?: string[]): void;
  getWebSockets(tag?: string): WebSocket[];
}

interface ExecutionContext {
  waitUntil(promise: Promise<unknown>): void;
  passThroughOnException(): void;
}

declare var WebSocketPair: {
  new (): { 0: WebSocket; 1: WebSocket };
};

interface ResponseInit {
  webSocket?: WebSocket;
}

interface EmailAddressSpec {
  email: string;
  name?: string;
}

interface CloudflareSendEmailMessage {
  to: string | EmailAddressSpec | Array<string | EmailAddressSpec>;
  from: string | EmailAddressSpec;
  replyTo?: string | EmailAddressSpec;
  subject: string;
  text?: string;
  html?: string;
  headers?: Record<string, string>;
}

interface SendEmailBinding {
  send(message: CloudflareSendEmailMessage): Promise<{ messageId?: string } | void>;
}

interface ForwardableEmailMessage {
  readonly from: string;
  readonly to: string;
  readonly headers: Headers;
  readonly raw: ReadableStream<Uint8Array>;
  readonly rawSize?: number;
  forward(rcptTo: string, headers?: Headers): Promise<void>;
  reply(message: CloudflareSendEmailMessage): Promise<void>;
  setReject(reason: string): void;
}

