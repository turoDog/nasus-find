# nasus-find

<p align="center">
  <a href="../../README.md">简体中文</a> |
  <a href="README.en.md">English</a> |
  <strong>日本語</strong> |
  <a href="README.ko.md">한국어</a> |
  <a href="README.es.md">Español</a> |
  <a href="README.de.md">Deutsch</a> |
  <a href="README.ru.md">Русский</a> |
  <a href="README.fr.md">Français</a> |
  <a href="README.hi.md">हिन्दी</a>
</p>

Windows 開発者と AI ヘビーユーザー向けのオープンソース超高速ローカル検索ワークベンチ（Rust + Tauri v2）。OS 標準検索より速く、従来のファイル検索ツールよりも開発・AI ワークフローに最適化されたローカル統合ハブを目指しています。

> 現在のステータス：MVP 2 および新コマンドデッキ UI 完了（32 B コンパクトメモリインデックス、独立読み取り専用 NTFS MFT / USN サービス、`tantivy 0.27` + 辞書不要 CJK Bigram 全文検索に加え、1 行統合コマンドバー、全画面 8 色ライト/ダークテーマ、4 種のアンビエント背景、テーマ連動ベクターロゴ／トレイアイコン、中英バイリンガル UI を搭載）。

## スクリーンショット

**ウォームクリーム（ライト）-- 全文検索と AI 会話ログの即時プレビュー**

![ウォームクリームライト -- 全文検索と AI 会話プレビュー](../images/showcase-light.png)

**トワイライトコバルト（ダーク + 蛍エフェクト）-- ナレッジ全文ハイライトと Markdown プレビュー**

![トワイライトコバルトダーク -- ナレッジ全文ハイライトと Markdown プレビュー](../images/showcase-dark.png)

**ノルディックパイン（設定）-- 8 色テーマ・4 種アンビエント背景・言語・インデックス管理**

![ノルディックパイン設定 -- 外観テーマ・動的背景・インデックスモード管理](../images/showcase-settings.png)

## 主な特徴

- **コンパクト並列インデックスエンジン**：32 B `CompactNode` + 連続 UTF-8 `StringArena` + 疎な `PinyinPool` + 4 B 文字ビットマスク L2 事前フィルタ + マルチスレッド分割 Top-K 検索。102 万件の合成ノードで常駐メモリ **60.90 MB**、典型的な入力クエリ **1.92--13.31 ms** を実測。
- **デュアルモード高速検索（ワークスペース / フルディスク NTFS）**：メインアプリは常に UAC 不要の一般ユーザー権限で動作し、`.gitignore` 対応のワークスペース走査とリアルタイム監視を標準提供。必要に応じて 311 KB の独立サービス `nasus-find-ntfs.exe` を 1 回だけ管理者昇格インストールすることで、SDDL 保護付きバイナリ Named Pipe 経由のフルディスク NTFS 秒速検索と 200 ms USN 差分同期を有効化できます。
- **中国語ピンイン・キャメルケース対応**：ピンイン（全拼 / 頭文字）、キャメルケース略称、Windows 向け複合検索構文、`.gitignore` とノイズディレクトリの自動降格、Frecency 頻度ランキング永続化をネイティブサポート。
- **ローカル AI 会話の読み取り専用検索 & 全文検索（MVP 2）**：Antigravity / Gemini、Codex、Claude Code のローカルセッションを読み取り専用で安全に解析。組み込みの `tantivy 0.27` + 辞書不要 CJK Bigram/Unigram エンジンにより、`fts:` / `fts:ai:` / `fts:doc:` または上部タブから長文 AI 会話と指定ナレッジフォルダ（Markdown / メモ / コード）を全文検索でき、ハイライトスニペット表示と該当ターンへの自動位置合わせに対応。15 MB の `IndexWriter` はコミット直後に解放し、フィンガープリントによる増分同期のみ実行（フルディスク本文走査は行いません）。
- **リッチプレビューと快適な操作性**：コード構文ハイライト、Markdown レンダリング / ソース切替、4 MB 以下の画像インライン表示（サンドボックス SVG 含む）、フォルダ構造のクリックドリルダウン / ダブルクリック起動、削除可能なフィルタチップ、検索履歴呼び出し、記憶付きドラッグ分割ペイン。
- **8 種の全画面カラーテーマ・動的背景・中英切替**：システム連動 / ライト / ダークと 8 種の全画面カラーテーマ、テーマ連動レーダーパルス・ベクターロゴ、簡体字中国語 / English の即時切替、さらに「雷雨（窓面水滴付き）/ 初雪（積雪付き）/ 流星 / 蛍（境界線リング発光付き）」の 4 種アンビエント背景を搭載（デフォルトオフ時は 0 KB、非表示時は自動一時停止）。
- **洗練された Windows デスクトップ体験**：単一インスタンス保護と再起動時フォーカス復帰、フォーカス喪失時の自動非表示（ネイティブダイアログ誤閉防止ガード付き）、実環境 IDE 自動検出（Cursor / VS Code / IntelliJ IDEA、黒いコンソール画面なし）、グローバルショートカット変更、UAC 不要のスタートアップ登録。

## インストールとソースからのビルド

**直接インストール（推奨）**：[GitHub Releases](https://github.com/turoDog/nasus-find/releases) からインストーラーをダウンロードしてください：

- `nasus-find_0.1.0_x64-setup.exe`（NSIS インストーラー、UAC 不要のワークスペースモードですぐに利用可能）
- `nasus-find_0.1.0_x64_en-US.msi`（Windows 標準 MSI インストーラー）
- フルディスク NTFS 秒速検索を使う場合は、オプションの `nasus-find-ntfs.exe` を同じフォルダに配置し、設定画面から「全ディスクサービスをインストール」をクリックしてください。

**ソースからの開発・ビルド**：Windows 10/11、Rust（`rustc` / `cargo`）、Visual Studio C++ Build Tools、Node.js（v26+ で検証済み）、WebView2 Runtime（Windows 11 標準搭載）が必要です。

ホットリロード開発モードの起動（Vite フロントエンド + Tauri ウィンドウ）：

```powershell
npm.cmd install
npm.cmd run tauri dev
```

独立リリース版（フロントエンド埋め込み、純 GUI）および NTFS サービスのビルド：

```powershell
npm.cmd run build
cargo build -p nasus-find --release --features custom-protocol -j 1
cargo build -p nasus-find-ntfs --release -j 1
```

ビルド成果物は `target\release\nasus-find.exe` と `target\release\nasus-find-ntfs.exe` に生成されます。

Windows インストーラー（NSIS / MSI）のビルド：

```powershell
npm.cmd run tauri build
```

## 検索構文（メモリ増加ゼロのリアルタイムフィルタ）

- **全文検索**：`fts:分散ロック`（AI 長文履歴 + ナレッジ文書をスニペット付きで検索）、`fts:ai: Redisson`（AI 会話のみ）、`fts:doc: ext:md 設計`（ナレッジ文書のみ）、`fts:設計 !廃止`（除外指定）
- **論理演算と除外**：スペースで AND（`"空白入りフレーズ"` 対応）、`|` で OR（`makefile | *.rs`）、`!` で NOT（`readme !node_modules`）
- **ワイルドカードと正規表現**：`*.rs`、`User*Service.java`、`regex:^IMG_\d+`
- **拡張子とカテゴリ**：`ext:rs;ts;tsx`、`noext:`、`kind:code|doc|image|video|audio|archive|config`、`file:` / `folder:` / `p:` / `ai:`
- **サイズと更新日時**：`size:>10mb`、`size:1mb..5mb`、`size:empty`、`dm:today`、`dm:7d`、`dm:2026-12-01..2026-12-30`
- **Windows パス限定とスマート貼付**：`D:\projects\ matcher`、`in:nasus`、`~/Desktop/`；`file:///...` や引用符付きパス、`:行番号:列番号` の貼付を自動整形

## 主なショートカットキー

- `Alt + Space`（設定で変更可能、競合時は自動フォールバック）：中央フローティング検索窓のグローバル表示 / 非表示
- `Ctrl + /` または `F1`：アプリ内構文・ショートカット早見表の開閉（サンプルをクリックして入力可能）
- `Ctrl + ,`：設定パネルの開閉、`F5` / `Ctrl + R`：バックグラウンドでインデックス再構築
- `↑` / `↓` または `Ctrl + N` / `Ctrl + P`：結果移動、`PageUp` / `PageDown`：ページ移動、`Ctrl + Tab`：範囲タブ切替
- `Alt + 1` ~ `Alt + 9`：1--9 番目を直接開く、`Alt + ↑ / ↓`：検索履歴の呼び出し、`Alt + P`：プレビュー開閉、`Ctrl + L`：検索欄へフォーカス＆全選択
- `Enter`：既定アプリで開く、`Ctrl + Enter` / `Ctrl + O`：エクスプローラーで場所を開く、`Ctrl + E`：既定 IDE で開く、`Ctrl + T`：ターミナルを開く
- `Ctrl + C`：フルパスまたは AI 会話をコピー、`Ctrl + Shift + C`：ファイル名のみコピー、`Esc`：段階的に戻る / ウィンドウ非表示

## 関連ドキュメント

- [ロードマップと検証記録](../../ROADMAP.md)
- [システムアーキテクチャ](../architecture.md)

## ライセンス

本プロジェクトは [MIT License](../../LICENSE) の下で公開されています。
