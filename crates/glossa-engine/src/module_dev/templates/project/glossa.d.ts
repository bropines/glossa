// Type declarations for the Glossa JavaScript module host API (QuickJS).

declare type ModuleErrorKind =
  | "bad_request"
  | "unsupported"
  | "source_language"
  | "target_language"
  | "missing_credential"
  | "bad_response"
  | "http"
  | "network"
  | "rate_limited"
  | "not_found"
  | "other";

declare class ModuleError extends Error {
  kind: ModuleErrorKind;
  retry_after_secs?: number;
  constructor(kind: ModuleErrorKind, message?: string, retryAfterSecs?: number);
}

interface FetchInit {
  method?: string;
  headers?: Record<string, string>;
  json?: unknown;
  form?: Record<string, string>;
  body?: string;
  timeout?: number;
  binary?: boolean;
}

interface FetchResponse {
  status: number;
  ok: boolean;
  headers: Record<string, string>;
  body: string;
  body_base64?: string;
  text(): string;
  json<T = any>(): T;
}

interface RawHttpRequest {
  method: string;
  url: string;
  headers?: Record<string, string>;
  body?: string;
  body_base64?: string;
  timeout_ms?: number;
  binary?: boolean;
}

interface ImageHandle {
  handle: number;
  width: number;
  height: number;
  channels?: number;
  transform?: number[];
}

interface EncodedImage {
  data_base64: string;
  mime: string;
  width?: number;
  height?: number;
}

interface HostImage {
  info(handle: ImageHandle | number): ImageHandle;
  fromBase64(dataBase64: string): ImageHandle;
  decode(dataBase64: string): ImageHandle;
  resize(img: ImageHandle | number, opts: { max_side?: number; width?: number; height?: number; scale?: number }): ImageHandle;
  crop(img: ImageHandle | number, opts: { x: number; y: number; width: number; height: number }): ImageHandle;
  grayscale(img: ImageHandle | number): ImageHandle;
  deskew(img: ImageHandle | number): ImageHandle;
  rotate(img: ImageHandle | number, opts: { angle?: number; degrees?: number }): ImageHandle;
  encode(img: ImageHandle | number, opts: { format: "png" | "jpeg" | "webp"; quality?: number }): EncodedImage;
  mapBoxBack(box: [number, number, number, number], img: ImageHandle): [number, number, number, number];
  free(img: ImageHandle | number): void;
}

interface HostCache {
  get<T = any>(key: string): T | null;
  set(key: string, value: unknown, ttlSecs?: number): void;
}

interface HostUi {
  update(state: Record<string, unknown>): void;
}

interface GlossaHost {
  options: Record<string, any>;
  fetch(url: string, init?: FetchInit): FetchResponse;
  http(req: RawHttpRequest): { status: number; headers: Record<string, string>; body: string; body_base64?: string };
  cache: HostCache;
  image: HostImage;
  ui: HostUi;
  log(level: "trace" | "debug" | "info" | "warn" | "error", message: string): void;
  t(key: string, ...args: unknown[]): string;
}

interface TranslateRequest {
  text: string;
  from: string;
  to: string;
  style?: string;
  glossary?: Record<string, string>;
  options: Record<string, any>;
}

interface TranslateResult {
  text: string;
  detected_from?: string | null;
  romanization?: string | null;
  alternatives?: string[];
}

interface DetectRequest {
  text: string;
  options: Record<string, any>;
}

interface DetectResult {
  lang: string;
  confidence?: number;
}

interface DictionaryRequest {
  text: string;
  from: string;
  to: string;
  exact?: boolean;
  options: Record<string, any>;
}

interface DictionaryArticle {
  headword: string;
  pronunciations?: Array<{ symbol: string; audio?: string }>;
  explanations?: Array<{ part_of_speech?: string; definitions: string[] }>;
  examples?: Array<{ source: string; target?: string }>;
}

interface SpeakRequest {
  text: string;
  lang: string;
  slow?: boolean;
  options: Record<string, any>;
}

interface SpeakResult {
  audio_base64: string;
  mime: string;
}

interface OcrBlock {
  level: "block" | "paragraph" | "line" | "word";
  text: string;
  bbox?: [number, number, number, number];
  children?: OcrBlock[];
}

interface RecognizeRequest {
  image_base64?: string;
  image_handle?: ImageHandle;
  lang: string;
  translate_to?: string | null;
  granularity?: string;
  options: Record<string, any>;
}

interface RecognizeResult {
  text: string;
  translation?: string | null;
  detected_lang?: string | null;
  blocks?: OcrBlock[];
}
