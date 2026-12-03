# 利用ガイド

- 初めてワークスペースを作る手順は[READMEの「使い始める」](../README.md#quick-start)に記載している。

<a id="install"></a>

## インストール

- LinuxまたはmacOS（x86_64、ARM64）に最新版をインストールする。

```sh
curl -fsSL https://github.com/m13yama/repvix/releases/latest/download/install.sh | bash
```

- インストーラーは配布バイナリのSHA-256チェックサムを検証し、`~/.local/bin`に配置する。
- 配布バイナリの導入にRustや`sudo`は不要である。
- Linux用のバイナリはmuslで静的リンクされている。
- インストールにはBash、curl、tar、および`sha256sum`（Linux）か`shasum`（macOS）が必要である。
- repvixの利用にはGitが必要である。
- `~/.local/bin`が`PATH`に含まれていない場合は、シェルの設定ファイルに次の行を追加する。

```sh
export PATH="$HOME/.local/bin:$PATH"
```

- 更新時はインストーラーを再実行する。
- バージョンは`--version`、配置先は`--install-dir`で指定する。

```sh
curl -fsSL https://github.com/m13yama/repvix/releases/latest/download/install.sh \
  | bash -s -- --version v3.0.0 --install-dir "$HOME/bin"
```

- バージョンと配置先は、`bash`の環境変数`REPVIX_VERSION`と`REPVIX_INSTALL_DIR`でも指定できる。
- インストーラーのオプションは、上の例の`bash -s --`に`--help`を渡すと確認できる。
- インストーラーを利用するには[リリース手順](../CONTRIBUTING.md#publishing-a-release)で配布ファイルが公開されている必要がある。
- 当初のv1.0.0とv1.1.0には配布バイナリとインストーラーが含まれていない。
- ローカルのソースからビルドする場合は、Rust 1.85以降で次を実行する。

```sh
cargo install --locked --path .
```

<a id="path-model"></a>

## 配置先と登録

- `workspace.base_path`の初期値は`.`であり、`repvix init`を実行したディレクトリを指す。
- 別の基準ディレクトリは`repvix init --base-path <パス>`でワークスペースルートからの相対パスまたは絶対パスとして指定する。
- `add`と`import`では既存または新しいグループ名を入力し、`clone`と`sync`では登録済みのグループ名を選ぶ。
- `--group <名前>`を指定するとグループ選択の対話を省略できる。
- グループが一つだけでも対話端末では名前を尋ね、入力を空のまま確定すると再入力を求める。
- 次の例では、`tools/setup`の登録と同時に新しいグループ`setup`を作る。

```text
$ repvix import tools/setup
Available groups: robot
Group name (existing or new): setup
```

- `add --path apps`は、取得元から求めた名前の前に`apps/`を付けて配置先を登録する。
- `add`で`--branch`を省略すると、取得元の既定ブランチを問い合わせる。
- 次の例では、手元にあるリポジトリを取り込み、特定の登録だけを解除する。

```sh
repvix init --base-path ../sources
repvix import --regex '^apps/' --group application
repvix list
repvix remove apps/frontend
```

- `import`は各作業ツリーの`origin`と現在のブランチを読み取り、detached HEADの場合は`--branch`の指定を必要とする。
- 解除後も作業ツリーはそのまま残り、`status`に定義外のリポジトリとして表示される。

### 複数のディレクトリを一つのルートで管理する

- 既存の作業ツリーを現在の場所で管理する場合は、共通の親ディレクトリで`repvix init`を実行する。
- 次の例では、新しいワークスペースを初期化し、`src/`配下を`robot`、セットアップ用の作業ツリーを`tools`として登録する。

```sh
repvix init
repvix import --regex '^src/' --group robot
repvix import tools/setup --group tools
repvix list
repvix sync --group robot
```

- チームで共有するファイルはルートの`.repvix/manifests/default.yaml`である。
- ワークスペース配下でコマンドを実行すると、最も近い`.repvix/manifests/`のあるルートの定義を使う。

<a id="workspace-commands"></a>

## マニフェストの保存と再現

- マニフェストの別名保存は全グループを対象とし、保存した構成は必要なグループから順にクローンできる。

- テストが通った組み合わせを保存するには、対話端末で次のコマンドを実行する。

```text
$ repvix manifest export qa-pass
Pin all repositories to their current commits? [y/N]
```

- `y`は各作業ツリーの実際のコミットを記録し、Enterは選択中の定義を複製する。
- 未コミットの変更が残っている場合は、該当する配置先を確認してから再度保存する。
- チームで構成を再現するには、共有されたマニフェストを選択してクローンする。

```sh
repvix manifest list
repvix manifest checkout qa-pass
repvix clone --group application
repvix status
```

- 選択グループの全登録先が未クローンで配置できる場合に限り、対話端末では次の確認が表示される。

```text
Roll back all new clones if any repository fails? [y/N]
```

- `y`で完全回復を選ぶと、失敗時に今回のクローンをすべて取り消す。
- Enterまたは`--recover`を省略した非対話環境では通常のクローンを行う。
- 自動実行で完全回復を選ぶには`repvix clone --group application --recover`を使う。
- 自動実行では`repvix manifest export qa-pass --pin`で固定し、`--copy`で定義を複製する。
- ブランチ追従の作業ツリーを取得元の新しい先端へ進めるには`repvix sync --group application`を実行する。
- `strict: true`では登録先や取得元の不一致があれば作業ツリーの変更前に停止する。

<a id="bash-completion"></a>

## Bashの補完

- 現在のシェルで補完を有効にする。

```sh
source <(repvix completions bash)
```

- ユーザー単位で補完スクリプトをインストールする。

```sh
mkdir -p ~/.local/share/bash-completion/completions
repvix completions bash \
  > ~/.local/share/bash-completion/completions/repvix
```

- 生成されたスクリプトは単独で動作し、`bash-completion`パッケージの補助関数を必要としない。
