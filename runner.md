<!-- [LAYER: UI] -->

Okay. This is the distinction we need to get absolutely right.

The execution plane is not complete when HEAV3NS successfully sends a request to an inference provider. It's complete when the user receives a usable, attributable, persisted result.

Let's constrain the experiment exactly as you've specified:

- Cloudflare is our infrastructure substrate.
- GALXAI contributes the shard, pools, and federation concepts.
- Inference happens through external providers.
- Users supply their own API keys.
- No local inference.
- No physical worker fleet for this iteration.
- No attempt to become an infrastructure provider.

The product we're building is effectively a federated inference and execution router with durable result delivery.

The critical design question is how to preserve task identity, execution state, and results across the entire journey.

# 1. What GALX actually gives us

After inspecting the repository, I think there are three architectural ideas worth carrying forward.

The important discovery is that GALX has evolved beyond a simple load balancer.

Its current federation design separates credential ownership, capability discovery, admission, execution ownership, and result settlement. In particular, ADR 0126 establishes capability-aware shard assignment, while the current federation strategy distinguishes eligibility from load.&#x20;

[image](https://www.google.com/s2/favicons?domain=https://github.com\&sz=32)

CardSorting/GALXAI · GitHub+1



Here's how I'd translate those concepts.

| GALX concept        | HEAV3NS Cloud Fabric equivalent                                    |
| ------------------- | ------------------------------------------------------------------ |
| Shard               | Individual customer-owned provider credential and its capabilities |
| Pool                | Collection of eligible shards serving a compatible workload        |
| Federation          | Coordination and routing across independent pools                  |
| Capability registry | Provider/model capability index                                    |
| Shard selection     | Capability-aware credential selection                              |
| Cooldown            | Provider rate-limit and failure state                              |
| Lease               | Exclusive execution reservation                                    |
| Relay               | Cloudflare inference execution gateway                             |
| Receipt             | Durable execution and result record                                |

There is one important change.

GALX's shards are not necessarily our shards in the credential-ownership sense.

GALX has a managed account/credential registry. Our initial product has customer-owned API keys.

Therefore, every shard must belong to a tenant.

We must never accidentally create a shared pool of customer credentials.

## 2. The proposed shard architecture

A shard represents a usable inference connection.

For example:

Tenant: Customer A

OpenAI API connection

Credential: encrypted reference · Shard A1

Eligible

Anthropic API connection

Credential: encrypted reference · Shard A2

Eligible

Second OpenAI API connection

Credential: encrypted reference · Shard A3

Cooldown

A shard contains:

- Tenant ownership.
- Provider identity.
- Encrypted credential reference.
- Supported models.
- Supported capabilities.
- Credential revision.
- Current availability.
- Rate-limit state.
- Active reservations.
- Failure history.
- Provider-specific configuration.

The plaintext API key is only decrypted when an authorized execution needs it.

A provider key is not itself proof that every model is accessible. Model discovery and actual capability evidence must remain separate.

This is directly inspired by GALX's capability-aware registry, which requires fresh model evidence before admitting requests.&#x20;

[image](https://www.google.com/s2/favicons?domain=https://github.com\&sz=32)

CardSorting/GALXAI · GitHub+1



## 3. Pools become workload-specific

This is where things get interesting.

Rather than creating one giant provider pool, I'd create pools around compatible execution requirements.

For example:

\#chatgpt-mermaid-\_r_8bq\_{font-family:-apple-system-body,ui-sans-serif,-apple-system,system-ui,"Segoe UI",Helvetica,"Apple Color Emoji",Arial,sans-serif,"Segoe UI Emoji","Segoe UI Symbol";font-size:16px;fill:rgb(237, 237, 237);}@keyframes edge-animation-frame{from{stroke-dashoffset:0;}}@keyframes dash{to{stroke-dashoffset:0;}}#chatgpt-mermaid-\_r_8bq\_ .edge-animation-slow{stroke-dasharray:9,5!important;stroke-dashoffset:900;animation:dash 50s linear infinite;stroke-linecap:round;}#chatgpt-mermaid-\_r_8bq\_ .edge-animation-fast{stroke-dasharray:9,5!important;stroke-dashoffset:900;animation:dash 20s linear infinite;stroke-linecap:round;}#chatgpt-mermaid-\_r_8bq\_ .error-icon{fill:rgb(48, 48, 48);}#chatgpt-mermaid-\_r_8bq\_ .error-text{fill:rgb(237, 237, 237);stroke:rgb(237, 237, 237);}#chatgpt-mermaid-\_r_8bq\_ .edge-thickness-normal{stroke-width:1px;}#chatgpt-mermaid-\_r_8bq\_ .edge-thickness-thick{stroke-width:3.5px;}#chatgpt-mermaid-\_r_8bq\_ .edge-pattern-solid{stroke-dasharray:0;}#chatgpt-mermaid-\_r_8bq\_ .edge-thickness-invisible{stroke-width:0;fill:none;}#chatgpt-mermaid-\_r_8bq\_ .edge-pattern-dashed{stroke-dasharray:3;}#chatgpt-mermaid-\_r_8bq\_ .edge-pattern-dotted{stroke-dasharray:2;}#chatgpt-mermaid-\_r_8bq\_ .marker{fill:rgb(175, 175, 175);stroke:rgb(175, 175, 175);}#chatgpt-mermaid-\_r_8bq\_ .marker.cross{stroke:rgb(175, 175, 175);}#chatgpt-mermaid-\_r_8bq\_ svg{font-family:-apple-system-body,ui-sans-serif,-apple-system,system-ui,"Segoe UI",Helvetica,"Apple Color Emoji",Arial,sans-serif,"Segoe UI Emoji","Segoe UI Symbol";font-size:16px;}#chatgpt-mermaid-\_r_8bq\_ p{margin:0;}#chatgpt-mermaid-\_r_8bq\_ .label{font-family:-apple-system-body,ui-sans-serif,-apple-system,system-ui,"Segoe UI",Helvetica,"Apple Color Emoji",Arial,sans-serif,"Segoe UI Emoji","Segoe UI Symbol";color:rgb(237, 237, 237);}#chatgpt-mermaid-\_r_8bq\_ .cluster-label text{fill:rgb(237, 237, 237);}#chatgpt-mermaid-\_r_8bq\_ .cluster-label span{color:rgb(237, 237, 237);}#chatgpt-mermaid-\_r_8bq\_ .cluster-label span p{background-color:transparent;}#chatgpt-mermaid-\_r_8bq\_ .label text,#chatgpt-mermaid-\_r_8bq\_ span{fill:rgb(237, 237, 237);color:rgb(237, 237, 237);}#chatgpt-mermaid-\_r_8bq\_ .node rect,#chatgpt-mermaid-\_r_8bq\_ .node circle,#chatgpt-mermaid-\_r_8bq\_ .node ellipse,#chatgpt-mermaid-\_r_8bq\_ .node polygon,#chatgpt-mermaid-\_r_8bq\_ .node path{fill:rgb(9, 23, 44);stroke:rgb(31, 78, 148);stroke-width:1px;}#chatgpt-mermaid-\_r_8bq\_ .rough-node .label text,#chatgpt-mermaid-\_r_8bq\_ .node .label text,#chatgpt-mermaid-\_r_8bq\_ .image-shape .label,#chatgpt-mermaid-\_r_8bq\_ .icon-shape .label{text-anchor:middle;}#chatgpt-mermaid-\_r_8bq\_ .node .katex path{fill:#000;stroke:#000;stroke-width:1px;}#chatgpt-mermaid-\_r_8bq\_ .rough-node .label,#chatgpt-mermaid-\_r_8bq\_ .node .label,#chatgpt-mermaid-\_r_8bq\_ .image-shape .label,#chatgpt-mermaid-\_r_8bq\_ .icon-shape .label{text-align:center;}#chatgpt-mermaid-\_r_8bq\_ .node.clickable{cursor:pointer;}#chatgpt-mermaid-\_r_8bq\_ .root .anchor path{fill:rgb(175, 175, 175)!important;stroke-width:0;stroke:rgb(175, 175, 175);}#chatgpt-mermaid-\_r_8bq\_ .arrowheadPath{fill:rgb(175, 175, 175);}#chatgpt-mermaid-\_r_8bq\_ .edgePath .path{stroke:rgb(175, 175, 175);stroke-width:1px;}#chatgpt-mermaid-\_r_8bq\_ .flowchart-link{stroke:rgb(175, 175, 175);fill:none;}#chatgpt-mermaid-\_r_8bq\_ .edgeLabel{background-color:rgb(0, 0, 0);text-align:center;}#chatgpt-mermaid-\_r_8bq\_ .edgeLabel p{background-color:rgb(0, 0, 0);}#chatgpt-mermaid-\_r_8bq\_ .edgeLabel rect{opacity:0.5;background-color:rgb(0, 0, 0);fill:rgb(0, 0, 0);}#chatgpt-mermaid-\_r_8bq\_ .labelBkg{background-color:rgba(0, 0, 0, 0.5);}#chatgpt-mermaid-\_r_8bq\_ .cluster rect{fill:rgb(48, 48, 48);stroke:rgba(255, 255, 255, 0.15);stroke-width:1px;}#chatgpt-mermaid-\_r_8bq\_ .cluster text{fill:rgb(237, 237, 237);}#chatgpt-mermaid-\_r_8bq\_ .cluster span{color:rgb(237, 237, 237);}#chatgpt-mermaid-\_r_8bq\_ div.mermaidTooltip{position:absolute;text-align:center;max-width:200px;padding:2px;font-family:-apple-system-body,ui-sans-serif,-apple-system,system-ui,"Segoe UI",Helvetica,"Apple Color Emoji",Arial,sans-serif,"Segoe UI Emoji","Segoe UI Symbol";font-size:12px;background:rgb(48, 48, 48);border:1px solid rgba(255, 255, 255, 0.15);border-radius:2px;pointer-events:none;z-index:100;}#chatgpt-mermaid-\_r_8bq\_ .flowchartTitleText{text-anchor:middle;font-size:18px;fill:rgb(237, 237, 237);}#chatgpt-mermaid-\_r_8bq\_ rect.text{fill:none;stroke-width:0;}#chatgpt-mermaid-\_r_8bq\_ .icon-shape,#chatgpt-mermaid-\_r_8bq\_ .image-shape{background-color:rgb(0, 0, 0);text-align:center;}#chatgpt-mermaid-\_r_8bq\_ .icon-shape p,#chatgpt-mermaid-\_r_8bq\_ .image-shape p{background-color:rgb(0, 0, 0);padding:2px;}#chatgpt-mermaid-\_r_8bq\_ .icon-shape .label rect,#chatgpt-mermaid-\_r_8bq\_ .image-shape .label rect{opacity:0.5;background-color:rgb(0, 0, 0);fill:rgb(0, 0, 0);}#chatgpt-mermaid-\_r_8bq\_ .label-icon{display:inline-block;height:1em;overflow:visible;vertical-align:-0.125em;}#chatgpt-mermaid-\_r_8bq\_ .node .label-icon path{fill:currentColor;stroke:revert;stroke-width:revert;}#chatgpt-mermaid-\_r_8bq\_ .node .neo-node{stroke:rgb(31, 78, 148);}#chatgpt-mermaid-\_r_8bq\_ [data-look="neo"].node rect,#chatgpt-mermaid-\_r_8bq\_ [data-look="neo"].cluster rect,#chatgpt-mermaid-\_r_8bq\_ [data-look="neo"].node polygon{stroke:url(#chatgpt-mermaid-\_r_8bq\_-gradient);filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\_r_8bq\_ [data-look="neo"].swimlane.cluster rect{filter:none;}#chatgpt-mermaid-\_r_8bq\_ [data-look="neo"].node path{stroke:url(#chatgpt-mermaid-\_r_8bq\_-gradient);stroke-width:1px;}#chatgpt-mermaid-\_r_8bq\_ [data-look="neo"].node .outer-path{filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\_r_8bq\_ [data-look="neo"].node .neo-line path{stroke:rgb(31, 78, 148);filter:none;}#chatgpt-mermaid-\_r_8bq\_ [data-look="neo"].node circle{stroke:url(#chatgpt-mermaid-\_r_8bq\_-gradient);filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\_r_8bq\_ [data-look="neo"].node circle .state-start{fill:#000000;}#chatgpt-mermaid-\_r_8bq\_ [data-look="neo"].icon-shape .icon{fill:url(#chatgpt-mermaid-\_r_8bq\_-gradient);filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\_r_8bq\_ [data-look="neo"].icon-shape .icon-neo path{stroke:url(#chatgpt-mermaid-\_r_8bq\_-gradient);filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\_r_8bq\_ .node text{font-size:14px;font-weight:600;letter-spacing:normal;fill:rgb(232, 232, 232);}#chatgpt-mermaid-\_r_8bq\_ .edgeLabels text{font-size:13px;font-weight:600;letter-spacing:-0.08px;fill:rgb(232, 232, 232);}#chatgpt-mermaid-\_r_8bq\_ .node tspan[font-weight="normal"],#chatgpt-mermaid-\_r_8bq\_ .edgeLabels tspan[font-weight="normal"]{font-weight:600;}#chatgpt-mermaid-\_r_8bq\_ .edgeLabel .label rect{opacity:1;rx:13px;ry:13px;fill:rgb(19, 19, 19);stroke:rgb(47, 47, 47);stroke-width:1px;}#chatgpt-mermaid-\_r_8bq\_ .node rect,#chatgpt-mermaid-\_r_8bq\_ .node circle,#chatgpt-mermaid-\_r_8bq\_ .node ellipse,#chatgpt-mermaid-\_r_8bq\_ .node polygon,#chatgpt-mermaid-\_r_8bq\_ .node path{fill:rgb(24, 24, 24);stroke:rgba(255, 255, 255, 0.1);stroke-width:1px;}#chatgpt-mermaid-\_r_8bq\_ .node rect{rx:16px;ry:16px;}#chatgpt-mermaid-\_r_8bq\_ .mermaid-decision .label-container{fill:rgb(19, 19, 19);stroke:rgb(47, 47, 47);stroke-dasharray:2,2;}#chatgpt-mermaid-\_r_8bq\_ .edgePaths .flowchart-link{stroke:rgb(175, 175, 175);stroke-width:1px;stroke-linecap:round;stroke-linejoin:round;}#chatgpt-mermaid-\_r_8bq\_ .marker{fill:rgb(175, 175, 175);stroke:rgb(175, 175, 175);}#chatgpt-mermaid-\_r_8bq\_ :root{--mermaid-font-family:-apple-system-body,ui-sans-serif,-apple-system,system-ui,"Segoe UI",Helvetica,"Apple Color Emoji",Arial,sans-serif,"Segoe UI Emoji","Segoe UI Symbol";}Tenant AReasoning PoolFast Inference PoolCode Generation PoolOpenAI Shard A1Anthropic Shard A2OpenAI Shard A1Anthropic Shard A2OpenAI Shard A1Capability: reasoningCapability: reasoningCapability: low latencyCapability: low latencyCapability: tools and code

Notice something important: a shard can participate in multiple logical pools.

The pool does not own the credential. It references the shard and applies its own selection policy.

This gives us:

- Model-specific routing.
- Workload-specific routing.
- Different concurrency limits.
- Different provider preferences.
- Independent cooldowns.
- Different routing policies.

A single OpenAI API key could serve several compatible workloads without duplicating its credential record.

The pool decides which shard is eligible. The shard remains the authority for its actual provider connection.

## 4. Federation becomes the coordination layer

This is the part I'd preserve most faithfully from GALX.

Federation should not mean that all providers are merged into one undifferentiated pool.

It means that independent pools can participate in a common routing fabric while retaining their own ownership, capabilities, and execution state.

[“celld” Frees Durable Objects from Cloudflare, Using S3 as the Coordination Layer for Self-Hosting | XenoSpectrum](https://images.openai.com/static-rsc-4/jNongLcxWoilzqVzWQUKqpRJc51_TVZ2qgaU18JLhPYZKGw33fK4lF6-D0gorsVkQGLkK2YU7fraxMwg7DqE_BTSqVoIrR4K9tOOtdaxibSCxDXOpR_3SXNy2MkUYmHq5wAVJZtQWk0P5PD_rGnpE57j75JTmoAlwGA8duG3gpk?purpose=inline)

[xenospectrum.com](https://xenospectrum.com/en/celld-durable-objects-self-hosted/?utm_source=chatgpt.com)

\#chatgpt-mermaid-\_r_8c4\_{font-family:-apple-system-body,ui-sans-serif,-apple-system,system-ui,"Segoe UI",Helvetica,"Apple Color Emoji",Arial,sans-serif,"Segoe UI Emoji","Segoe UI Symbol";font-size:16px;fill:rgb(237, 237, 237);}@keyframes edge-animation-frame{from{stroke-dashoffset:0;}}@keyframes dash{to{stroke-dashoffset:0;}}#chatgpt-mermaid-\_r_8c4\_ .edge-animation-slow{stroke-dasharray:9,5!important;stroke-dashoffset:900;animation:dash 50s linear infinite;stroke-linecap:round;}#chatgpt-mermaid-\_r_8c4\_ .edge-animation-fast{stroke-dasharray:9,5!important;stroke-dashoffset:900;animation:dash 20s linear infinite;stroke-linecap:round;}#chatgpt-mermaid-\_r_8c4\_ .error-icon{fill:rgb(48, 48, 48);}#chatgpt-mermaid-\_r_8c4\_ .error-text{fill:rgb(237, 237, 237);stroke:rgb(237, 237, 237);}#chatgpt-mermaid-\_r_8c4\_ .edge-thickness-normal{stroke-width:1px;}#chatgpt-mermaid-\_r_8c4\_ .edge-thickness-thick{stroke-width:3.5px;}#chatgpt-mermaid-\_r_8c4\_ .edge-pattern-solid{stroke-dasharray:0;}#chatgpt-mermaid-\_r_8c4\_ .edge-thickness-invisible{stroke-width:0;fill:none;}#chatgpt-mermaid-\_r_8c4\_ .edge-pattern-dashed{stroke-dasharray:3;}#chatgpt-mermaid-\_r_8c4\_ .edge-pattern-dotted{stroke-dasharray:2;}#chatgpt-mermaid-\_r_8c4\_ .marker{fill:rgb(175, 175, 175);stroke:rgb(175, 175, 175);}#chatgpt-mermaid-\_r_8c4\_ .marker.cross{stroke:rgb(175, 175, 175);}#chatgpt-mermaid-\_r_8c4\_ svg{font-family:-apple-system-body,ui-sans-serif,-apple-system,system-ui,"Segoe UI",Helvetica,"Apple Color Emoji",Arial,sans-serif,"Segoe UI Emoji","Segoe UI Symbol";font-size:16px;}#chatgpt-mermaid-\_r_8c4\_ p{margin:0;}#chatgpt-mermaid-\_r_8c4\_ .label{font-family:-apple-system-body,ui-sans-serif,-apple-system,system-ui,"Segoe UI",Helvetica,"Apple Color Emoji",Arial,sans-serif,"Segoe UI Emoji","Segoe UI Symbol";color:rgb(237, 237, 237);}#chatgpt-mermaid-\_r_8c4\_ .cluster-label text{fill:rgb(237, 237, 237);}#chatgpt-mermaid-\_r_8c4\_ .cluster-label span{color:rgb(237, 237, 237);}#chatgpt-mermaid-\_r_8c4\_ .cluster-label span p{background-color:transparent;}#chatgpt-mermaid-\_r_8c4\_ .label text,#chatgpt-mermaid-\_r_8c4\_ span{fill:rgb(237, 237, 237);color:rgb(237, 237, 237);}#chatgpt-mermaid-\_r_8c4\_ .node rect,#chatgpt-mermaid-\_r_8c4\_ .node circle,#chatgpt-mermaid-\_r_8c4\_ .node ellipse,#chatgpt-mermaid-\_r_8c4\_ .node polygon,#chatgpt-mermaid-\_r_8c4\_ .node path{fill:rgb(9, 23, 44);stroke:rgb(31, 78, 148);stroke-width:1px;}#chatgpt-mermaid-\_r_8c4\_ .rough-node .label text,#chatgpt-mermaid-\_r_8c4\_ .node .label text,#chatgpt-mermaid-\_r_8c4\_ .image-shape .label,#chatgpt-mermaid-\_r_8c4\_ .icon-shape .label{text-anchor:middle;}#chatgpt-mermaid-\_r_8c4\_ .node .katex path{fill:#000;stroke:#000;stroke-width:1px;}#chatgpt-mermaid-\_r_8c4\_ .rough-node .label,#chatgpt-mermaid-\_r_8c4\_ .node .label,#chatgpt-mermaid-\_r_8c4\_ .image-shape .label,#chatgpt-mermaid-\_r_8c4\_ .icon-shape .label{text-align:center;}#chatgpt-mermaid-\_r_8c4\_ .node.clickable{cursor:pointer;}#chatgpt-mermaid-\_r_8c4\_ .root .anchor path{fill:rgb(175, 175, 175)!important;stroke-width:0;stroke:rgb(175, 175, 175);}#chatgpt-mermaid-\_r_8c4\_ .arrowheadPath{fill:rgb(175, 175, 175);}#chatgpt-mermaid-\_r_8c4\_ .edgePath .path{stroke:rgb(175, 175, 175);stroke-width:1px;}#chatgpt-mermaid-\_r_8c4\_ .flowchart-link{stroke:rgb(175, 175, 175);fill:none;}#chatgpt-mermaid-\_r_8c4\_ .edgeLabel{background-color:rgb(0, 0, 0);text-align:center;}#chatgpt-mermaid-\_r_8c4\_ .edgeLabel p{background-color:rgb(0, 0, 0);}#chatgpt-mermaid-\_r_8c4\_ .edgeLabel rect{opacity:0.5;background-color:rgb(0, 0, 0);fill:rgb(0, 0, 0);}#chatgpt-mermaid-\_r_8c4\_ .labelBkg{background-color:rgba(0, 0, 0, 0.5);}#chatgpt-mermaid-\_r_8c4\_ .cluster rect{fill:rgb(48, 48, 48);stroke:rgba(255, 255, 255, 0.15);stroke-width:1px;}#chatgpt-mermaid-\_r_8c4\_ .cluster text{fill:rgb(237, 237, 237);}#chatgpt-mermaid-\_r_8c4\_ .cluster span{color:rgb(237, 237, 237);}#chatgpt-mermaid-\_r_8c4\_ div.mermaidTooltip{position:absolute;text-align:center;max-width:200px;padding:2px;font-family:-apple-system-body,ui-sans-serif,-apple-system,system-ui,"Segoe UI",Helvetica,"Apple Color Emoji",Arial,sans-serif,"Segoe UI Emoji","Segoe UI Symbol";font-size:12px;background:rgb(48, 48, 48);border:1px solid rgba(255, 255, 255, 0.15);border-radius:2px;pointer-events:none;z-index:100;}#chatgpt-mermaid-\_r_8c4\_ .flowchartTitleText{text-anchor:middle;font-size:18px;fill:rgb(237, 237, 237);}#chatgpt-mermaid-\_r_8c4\_ rect.text{fill:none;stroke-width:0;}#chatgpt-mermaid-\_r_8c4\_ .icon-shape,#chatgpt-mermaid-\_r_8c4\_ .image-shape{background-color:rgb(0, 0, 0);text-align:center;}#chatgpt-mermaid-\_r_8c4\_ .icon-shape p,#chatgpt-mermaid-\_r_8c4\_ .image-shape p{background-color:rgb(0, 0, 0);padding:2px;}#chatgpt-mermaid-\_r_8c4\_ .icon-shape .label rect,#chatgpt-mermaid-\_r_8c4\_ .image-shape .label rect{opacity:0.5;background-color:rgb(0, 0, 0);fill:rgb(0, 0, 0);}#chatgpt-mermaid-\_r_8c4\_ .label-icon{display:inline-block;height:1em;overflow:visible;vertical-align:-0.125em;}#chatgpt-mermaid-\_r_8c4\_ .node .label-icon path{fill:currentColor;stroke:revert;stroke-width:revert;}#chatgpt-mermaid-\_r_8c4\_ .node .neo-node{stroke:rgb(31, 78, 148);}#chatgpt-mermaid-\_r_8c4\_ [data-look="neo"].node rect,#chatgpt-mermaid-\_r_8c4\_ [data-look="neo"].cluster rect,#chatgpt-mermaid-\_r_8c4\_ [data-look="neo"].node polygon{stroke:url(#chatgpt-mermaid-\_r_8c4\_-gradient);filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\_r_8c4\_ [data-look="neo"].swimlane.cluster rect{filter:none;}#chatgpt-mermaid-\_r_8c4\_ [data-look="neo"].node path{stroke:url(#chatgpt-mermaid-\_r_8c4\_-gradient);stroke-width:1px;}#chatgpt-mermaid-\_r_8c4\_ [data-look="neo"].node .outer-path{filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\_r_8c4\_ [data-look="neo"].node .neo-line path{stroke:rgb(31, 78, 148);filter:none;}#chatgpt-mermaid-\_r_8c4\_ [data-look="neo"].node circle{stroke:url(#chatgpt-mermaid-\_r_8c4\_-gradient);filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\_r_8c4\_ [data-look="neo"].node circle .state-start{fill:#000000;}#chatgpt-mermaid-\_r_8c4\_ [data-look="neo"].icon-shape .icon{fill:url(#chatgpt-mermaid-\_r_8c4\_-gradient);filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\_r_8c4\_ [data-look="neo"].icon-shape .icon-neo path{stroke:url(#chatgpt-mermaid-\_r_8c4\_-gradient);filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\_r_8c4\_ .node text{font-size:14px;font-weight:600;letter-spacing:normal;fill:rgb(232, 232, 232);}#chatgpt-mermaid-\_r_8c4\_ .edgeLabels text{font-size:13px;font-weight:600;letter-spacing:-0.08px;fill:rgb(232, 232, 232);}#chatgpt-mermaid-\_r_8c4\_ .node tspan[font-weight="normal"],#chatgpt-mermaid-\_r_8c4\_ .edgeLabels tspan[font-weight="normal"]{font-weight:600;}#chatgpt-mermaid-\_r_8c4\_ .edgeLabel .label rect{opacity:1;rx:13px;ry:13px;fill:rgb(19, 19, 19);stroke:rgb(47, 47, 47);stroke-width:1px;}#chatgpt-mermaid-\_r_8c4\_ .node rect,#chatgpt-mermaid-\_r_8c4\_ .node circle,#chatgpt-mermaid-\_r_8c4\_ .node ellipse,#chatgpt-mermaid-\_r_8c4\_ .node polygon,#chatgpt-mermaid-\_r_8c4\_ .node path{fill:rgb(24, 24, 24);stroke:rgba(255, 255, 255, 0.1);stroke-width:1px;}#chatgpt-mermaid-\_r_8c4\_ .node rect{rx:16px;ry:16px;}#chatgpt-mermaid-\_r_8c4\_ .mermaid-decision .label-container{fill:rgb(19, 19, 19);stroke:rgb(47, 47, 47);stroke-dasharray:2,2;}#chatgpt-mermaid-\_r_8c4\_ .edgePaths .flowchart-link{stroke:rgb(175, 175, 175);stroke-width:1px;stroke-linecap:round;stroke-linejoin:round;}#chatgpt-mermaid-\_r_8c4\_ .marker{fill:rgb(175, 175, 175);stroke:rgb(175, 175, 175);}#chatgpt-mermaid-\_r_8c4\_ :root{--mermaid-font-family:-apple-system-body,ui-sans-serif,-apple-system,system-ui,"Segoe UI",Helvetica,"Apple Color Emoji",Arial,sans-serif,"Segoe UI Emoji","Segoe UI Symbol";}Code FederationFast Inference FederationReasoning FederationCode PoolShard EFast PoolShard CShard DReasoning PoolShard AShard BHEAV3NS API GatewayFederation RouterTenant Pool DirectoryProvider APIProvider APIProvider APIProvider APIProvider API

The federation router resolves:

1. Which tenant owns the request?
2. Which pool can satisfy the requested model and capabilities?
3. Which shards are currently eligible?
4. Which shard has available capacity?
5. Which shard should receive the reservation?

I would implement this with three distinct responsibilities:

- Directory: Finds the appropriate pool.
- Pool coordinator: Selects and reserves a shard.
- Execution gateway: Performs the actual provider request.

For the initial implementation, these can all be Cloudflare Workers and Durable Objects. They don't need separate infrastructure products.

A pool coordinator can be a Durable Object keyed by tenant and pool identity. Its transactional storage manages reservations and concurrent admission.

That gives us a natural mapping from GALX's centralized ownership and lease model into Cloudflare's per-object coordination model.

# 5. Now the actual execution plane

This is the part that makes the architecture a product rather than an interesting router.

I would introduce a first-class object:

Execution Run.

Every user request creates a durable execution identity.

The execution run owns the lifecycle from admission through result delivery.

\#chatgpt-mermaid-\_r_8cb\_{font-family:-apple-system-body,ui-sans-serif,-apple-system,system-ui,"Segoe UI",Helvetica,"Apple Color Emoji",Arial,sans-serif,"Segoe UI Emoji","Segoe UI Symbol";font-size:16px;fill:rgb(237, 237, 237);}@keyframes edge-animation-frame{from{stroke-dashoffset:0;}}@keyframes dash{to{stroke-dashoffset:0;}}#chatgpt-mermaid-\_r_8cb\_ .edge-animation-slow{stroke-dasharray:9,5!important;stroke-dashoffset:900;animation:dash 50s linear infinite;stroke-linecap:round;}#chatgpt-mermaid-\_r_8cb\_ .edge-animation-fast{stroke-dasharray:9,5!important;stroke-dashoffset:900;animation:dash 20s linear infinite;stroke-linecap:round;}#chatgpt-mermaid-\_r_8cb\_ .error-icon{fill:rgb(48, 48, 48);}#chatgpt-mermaid-\_r_8cb\_ .error-text{fill:rgb(237, 237, 237);stroke:rgb(237, 237, 237);}#chatgpt-mermaid-\_r_8cb\_ .edge-thickness-normal{stroke-width:1px;}#chatgpt-mermaid-\_r_8cb\_ .edge-thickness-thick{stroke-width:3.5px;}#chatgpt-mermaid-\_r_8cb\_ .edge-pattern-solid{stroke-dasharray:0;}#chatgpt-mermaid-\_r_8cb\_ .edge-thickness-invisible{stroke-width:0;fill:none;}#chatgpt-mermaid-\_r_8cb\_ .edge-pattern-dashed{stroke-dasharray:3;}#chatgpt-mermaid-\_r_8cb\_ .edge-pattern-dotted{stroke-dasharray:2;}#chatgpt-mermaid-\_r_8cb\_ .marker{fill:rgb(175, 175, 175);stroke:rgb(175, 175, 175);}#chatgpt-mermaid-\_r_8cb\_ .marker.cross{stroke:rgb(175, 175, 175);}#chatgpt-mermaid-\_r_8cb\_ svg{font-family:-apple-system-body,ui-sans-serif,-apple-system,system-ui,"Segoe UI",Helvetica,"Apple Color Emoji",Arial,sans-serif,"Segoe UI Emoji","Segoe UI Symbol";font-size:16px;}#chatgpt-mermaid-\_r_8cb\_ p{margin:0;}#chatgpt-mermaid-\_r_8cb\_ defs [id$="-barbEnd"]{fill:rgb(175, 175, 175);stroke:rgb(175, 175, 175);}#chatgpt-mermaid-\_r_8cb\_ g.stateGroup text{fill:rgb(31, 78, 148);stroke:none;font-size:10px;}#chatgpt-mermaid-\_r_8cb\_ g.stateGroup text{fill:rgb(237, 237, 237);stroke:none;font-size:10px;}#chatgpt-mermaid-\_r_8cb\_ g.stateGroup .state-title{font-weight:bolder;fill:rgb(237, 237, 237);}#chatgpt-mermaid-\_r_8cb\_ g.stateGroup rect{fill:rgb(9, 23, 44);stroke:rgb(31, 78, 148);}#chatgpt-mermaid-\_r_8cb\_ g.stateGroup line{stroke:rgb(175, 175, 175);stroke-width:1;}#chatgpt-mermaid-\_r_8cb\_ .transition{stroke:rgb(175, 175, 175);stroke-width:1;fill:none;}#chatgpt-mermaid-\_r_8cb\_ .stateGroup .composit{fill:transparent;border-bottom:1px;}#chatgpt-mermaid-\_r_8cb\_ .stateGroup .alt-composit{fill:#e0e0e0;border-bottom:1px;}#chatgpt-mermaid-\_r_8cb\_ .state-note{stroke:rgb(58, 132, 63);fill:rgb(48, 48, 48);}#chatgpt-mermaid-\_r_8cb\_ .state-note text{fill:rgb(237, 237, 237);stroke:none;font-size:10px;}#chatgpt-mermaid-\_r_8cb\_ .stateLabel .box{stroke:none;stroke-width:0;fill:rgb(9, 23, 44);opacity:0.5;}#chatgpt-mermaid-\_r_8cb\_ .edgeLabel .label rect{fill:rgb(9, 23, 44);opacity:0.5;}#chatgpt-mermaid-\_r_8cb\_ .edgeLabel{background-color:rgb(0, 0, 0);text-align:center;}#chatgpt-mermaid-\_r_8cb\_ .edgeLabel p{background-color:rgb(0, 0, 0);}#chatgpt-mermaid-\_r_8cb\_ .edgeLabel rect{opacity:0.5;background-color:rgb(0, 0, 0);fill:rgb(0, 0, 0);}#chatgpt-mermaid-\_r_8cb\_ .edgeLabel .label text{fill:rgb(237, 237, 237);}#chatgpt-mermaid-\_r_8cb\_ .label div .edgeLabel{color:rgb(237, 237, 237);}#chatgpt-mermaid-\_r_8cb\_ .stateLabel text{fill:rgb(237, 237, 237);font-size:10px;font-weight:bold;}#chatgpt-mermaid-\_r_8cb\_ .node circle.state-start{fill:rgb(175, 175, 175);stroke:rgb(175, 175, 175);}#chatgpt-mermaid-\_r_8cb\_ .node .fork-join{fill:rgb(175, 175, 175);stroke:rgb(175, 175, 175);}#chatgpt-mermaid-\_r_8cb\_ .node circle.state-end{fill:rgb(31, 78, 148);stroke:transparent;stroke-width:1.5;}#chatgpt-mermaid-\_r_8cb\_ .end-state-inner{fill:transparent;stroke-width:1.5;}#chatgpt-mermaid-\_r_8cb\_ .node rect{fill:rgb(9, 23, 44);stroke:rgb(31, 78, 148);stroke-width:1px;}#chatgpt-mermaid-\_r_8cb\_ .node polygon{fill:rgb(9, 23, 44);stroke:rgb(31, 78, 148);stroke-width:1px;}#chatgpt-mermaid-\_r_8cb\_ [id$="-barbEnd"]{fill:rgb(175, 175, 175);}#chatgpt-mermaid-\_r_8cb\_ .statediagram-cluster rect{fill:rgb(9, 23, 44);stroke:rgb(31, 78, 148);stroke-width:1px;}#chatgpt-mermaid-\_r_8cb\_ .cluster-label,#chatgpt-mermaid-\_r_8cb\_ .nodeLabel{color:rgb(237, 237, 237);}#chatgpt-mermaid-\_r_8cb\_ .statediagram-cluster rect.outer{rx:5px;ry:5px;}#chatgpt-mermaid-\_r_8cb\_ .statediagram-state .divider{stroke:rgb(31, 78, 148);}#chatgpt-mermaid-\_r_8cb\_ .statediagram-state .title-state{rx:5px;ry:5px;}#chatgpt-mermaid-\_r_8cb\_ .statediagram-cluster.statediagram-cluster .inner{fill:transparent;}#chatgpt-mermaid-\_r_8cb\_ .statediagram-cluster.statediagram-cluster-alt .inner{fill:rgb(48, 48, 48);}#chatgpt-mermaid-\_r_8cb\_ .statediagram-cluster .inner{rx:0;ry:0;}#chatgpt-mermaid-\_r_8cb\_ .statediagram-state rect.basic{rx:5px;ry:5px;}#chatgpt-mermaid-\_r_8cb\_ .statediagram-state rect.divider{stroke-dasharray:10,10;fill:rgb(48, 48, 48);}#chatgpt-mermaid-\_r_8cb\_ .note-edge{stroke-dasharray:5;}#chatgpt-mermaid-\_r_8cb\_ .statediagram-note rect{fill:rgb(48, 48, 48);stroke:rgb(58, 132, 63);stroke-width:1px;rx:0;ry:0;}#chatgpt-mermaid-\_r_8cb\_ .statediagram-note rect{fill:rgb(48, 48, 48);stroke:rgb(58, 132, 63);stroke-width:1px;rx:0;ry:0;}#chatgpt-mermaid-\_r_8cb\_ .statediagram-note text{fill:rgb(237, 237, 237);}#chatgpt-mermaid-\_r_8cb\_ .statediagram-note .nodeLabel{color:rgb(237, 237, 237);}#chatgpt-mermaid-\_r_8cb\_ .statediagram .edgeLabel{color:red;}#chatgpt-mermaid-\_r_8cb\_ [id$="-dependencyStart"],#chatgpt-mermaid-\_r_8cb\_ [id$="-dependencyEnd"]{fill:rgb(175, 175, 175);stroke:rgb(175, 175, 175);stroke-width:1;}#chatgpt-mermaid-\_r_8cb\_ .statediagramTitleText{text-anchor:middle;font-size:18px;fill:rgb(237, 237, 237);}#chatgpt-mermaid-\_r_8cb\_ [data-look="neo"].statediagram-cluster rect{fill:rgb(9, 23, 44);stroke:url(#chatgpt-mermaid-\_r_8cb\_-gradient);stroke-width:1;}#chatgpt-mermaid-\_r_8cb\_ [data-look="neo"].statediagram-cluster rect.outer{rx:5px;ry:5px;filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\_r_8cb\_ .node .neo-node{stroke:rgb(31, 78, 148);}#chatgpt-mermaid-\_r_8cb\_ [data-look="neo"].node rect,#chatgpt-mermaid-\_r_8cb\_ [data-look="neo"].cluster rect,#chatgpt-mermaid-\_r_8cb\_ [data-look="neo"].node polygon{stroke:url(#chatgpt-mermaid-\_r_8cb\_-gradient);filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\_r_8cb\_ [data-look="neo"].swimlane.cluster rect{filter:none;}#chatgpt-mermaid-\_r_8cb\_ [data-look="neo"].node path{stroke:url(#chatgpt-mermaid-\_r_8cb\_-gradient);stroke-width:1px;}#chatgpt-mermaid-\_r_8cb\_ [data-look="neo"].node .outer-path{filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\_r_8cb\_ [data-look="neo"].node .neo-line path{stroke:rgb(31, 78, 148);filter:none;}#chatgpt-mermaid-\_r_8cb\_ [data-look="neo"].node circle{stroke:url(#chatgpt-mermaid-\_r_8cb\_-gradient);filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\_r_8cb\_ [data-look="neo"].node circle .state-start{fill:#000000;}#chatgpt-mermaid-\_r_8cb\_ [data-look="neo"].icon-shape .icon{fill:url(#chatgpt-mermaid-\_r_8cb\_-gradient);filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\_r_8cb\_ [data-look="neo"].icon-shape .icon-neo path{stroke:url(#chatgpt-mermaid-\_r_8cb\_-gradient);filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\_r_8cb\_ :root{--mermaid-font-family:-apple-system-body,ui-sans-serif,-apple-system,system-ui,"Segoe UI",Helvetica,"Apple Color Emoji",Arial,sans-serif,"Segoe UI Emoji","Segoe UI Symbol";}CREATEDVALIDATINGREJECTEDROUTINGRESERVEDUNAVAILABLEDISPATCHEDSTREAMINGFINALIZINGFAILEDUNKNOWNSUCCEEDEDDELIVEREDRECONCILING

Each run has:

| Field             | Purpose                            |
| ----------------- | ---------------------------------- |
| `run_id`          | Globally unique execution identity |
| `tenant_id`       | Verified ownership                 |
| `idempotency_key` | Duplicate submission protection    |
| `pool_id`         | Selected workload pool             |
| `shard_id`        | Selected provider connection       |
| `provider`        | Inference provider                 |
| `model`           | Requested model                    |
| `status`          | Current lifecycle state            |
| `attempt_id`      | Specific provider attempt          |
| `result_manifest` | R2 result reference                |
| `usage`           | Provider-reported usage            |
| `created_at`      | Submission timestamp               |
| `completed_at`    | Terminal timestamp                 |

The crucial design decision:

The execution run survives the provider connection, browser connection, and execution request.

The user's browser is a subscriber to the execution, not the owner of it.

This means a user can refresh their browser, lose connectivity, or return later and still retrieve the completed result.

## 6. Cloudflare execution architecture

Here is how I would actually implement it.

\#chatgpt-mermaid-\_r_8ci\_{font-family:-apple-system-body,ui-sans-serif,-apple-system,system-ui,"Segoe UI",Helvetica,"Apple Color Emoji",Arial,sans-serif,"Segoe UI Emoji","Segoe UI Symbol";font-size:16px;fill:rgb(237, 237, 237);}@keyframes edge-animation-frame{from{stroke-dashoffset:0;}}@keyframes dash{to{stroke-dashoffset:0;}}#chatgpt-mermaid-\_r_8ci\_ .edge-animation-slow{stroke-dasharray:9,5!important;stroke-dashoffset:900;animation:dash 50s linear infinite;stroke-linecap:round;}#chatgpt-mermaid-\_r_8ci\_ .edge-animation-fast{stroke-dasharray:9,5!important;stroke-dashoffset:900;animation:dash 20s linear infinite;stroke-linecap:round;}#chatgpt-mermaid-\_r_8ci\_ .error-icon{fill:rgb(48, 48, 48);}#chatgpt-mermaid-\_r_8ci\_ .error-text{fill:rgb(237, 237, 237);stroke:rgb(237, 237, 237);}#chatgpt-mermaid-\_r_8ci\_ .edge-thickness-normal{stroke-width:1px;}#chatgpt-mermaid-\_r_8ci\_ .edge-thickness-thick{stroke-width:3.5px;}#chatgpt-mermaid-\_r_8ci\_ .edge-pattern-solid{stroke-dasharray:0;}#chatgpt-mermaid-\_r_8ci\_ .edge-thickness-invisible{stroke-width:0;fill:none;}#chatgpt-mermaid-\_r_8ci\_ .edge-pattern-dashed{stroke-dasharray:3;}#chatgpt-mermaid-\_r_8ci\_ .edge-pattern-dotted{stroke-dasharray:2;}#chatgpt-mermaid-\_r_8ci\_ .marker{fill:rgb(175, 175, 175);stroke:rgb(175, 175, 175);}#chatgpt-mermaid-\_r_8ci\_ .marker.cross{stroke:rgb(175, 175, 175);}#chatgpt-mermaid-\_r_8ci\_ svg{font-family:-apple-system-body,ui-sans-serif,-apple-system,system-ui,"Segoe UI",Helvetica,"Apple Color Emoji",Arial,sans-serif,"Segoe UI Emoji","Segoe UI Symbol";font-size:16px;}#chatgpt-mermaid-\_r_8ci\_ p{margin:0;}#chatgpt-mermaid-\_r_8ci\_ .label{font-family:-apple-system-body,ui-sans-serif,-apple-system,system-ui,"Segoe UI",Helvetica,"Apple Color Emoji",Arial,sans-serif,"Segoe UI Emoji","Segoe UI Symbol";color:rgb(237, 237, 237);}#chatgpt-mermaid-\_r_8ci\_ .cluster-label text{fill:rgb(237, 237, 237);}#chatgpt-mermaid-\_r_8ci\_ .cluster-label span{color:rgb(237, 237, 237);}#chatgpt-mermaid-\_r_8ci\_ .cluster-label span p{background-color:transparent;}#chatgpt-mermaid-\_r_8ci\_ .label text,#chatgpt-mermaid-\_r_8ci\_ span{fill:rgb(237, 237, 237);color:rgb(237, 237, 237);}#chatgpt-mermaid-\_r_8ci\_ .node rect,#chatgpt-mermaid-\_r_8ci\_ .node circle,#chatgpt-mermaid-\_r_8ci\_ .node ellipse,#chatgpt-mermaid-\_r_8ci\_ .node polygon,#chatgpt-mermaid-\_r_8ci\_ .node path{fill:rgb(9, 23, 44);stroke:rgb(31, 78, 148);stroke-width:1px;}#chatgpt-mermaid-\_r_8ci\_ .rough-node .label text,#chatgpt-mermaid-\_r_8ci\_ .node .label text,#chatgpt-mermaid-\_r_8ci\_ .image-shape .label,#chatgpt-mermaid-\_r_8ci\_ .icon-shape .label{text-anchor:middle;}#chatgpt-mermaid-\_r_8ci\_ .node .katex path{fill:#000;stroke:#000;stroke-width:1px;}#chatgpt-mermaid-\_r_8ci\_ .rough-node .label,#chatgpt-mermaid-\_r_8ci\_ .node .label,#chatgpt-mermaid-\_r_8ci\_ .image-shape .label,#chatgpt-mermaid-\_r_8ci\_ .icon-shape .label{text-align:center;}#chatgpt-mermaid-\_r_8ci\_ .node.clickable{cursor:pointer;}#chatgpt-mermaid-\_r_8ci\_ .root .anchor path{fill:rgb(175, 175, 175)!important;stroke-width:0;stroke:rgb(175, 175, 175);}#chatgpt-mermaid-\_r_8ci\_ .arrowheadPath{fill:rgb(175, 175, 175);}#chatgpt-mermaid-\_r_8ci\_ .edgePath .path{stroke:rgb(175, 175, 175);stroke-width:1px;}#chatgpt-mermaid-\_r_8ci\_ .flowchart-link{stroke:rgb(175, 175, 175);fill:none;}#chatgpt-mermaid-\_r_8ci\_ .edgeLabel{background-color:rgb(0, 0, 0);text-align:center;}#chatgpt-mermaid-\_r_8ci\_ .edgeLabel p{background-color:rgb(0, 0, 0);}#chatgpt-mermaid-\_r_8ci\_ .edgeLabel rect{opacity:0.5;background-color:rgb(0, 0, 0);fill:rgb(0, 0, 0);}#chatgpt-mermaid-\_r_8ci\_ .labelBkg{background-color:rgba(0, 0, 0, 0.5);}#chatgpt-mermaid-\_r_8ci\_ .cluster rect{fill:rgb(48, 48, 48);stroke:rgba(255, 255, 255, 0.15);stroke-width:1px;}#chatgpt-mermaid-\_r_8ci\_ .cluster text{fill:rgb(237, 237, 237);}#chatgpt-mermaid-\_r_8ci\_ .cluster span{color:rgb(237, 237, 237);}#chatgpt-mermaid-\_r_8ci\_ div.mermaidTooltip{position:absolute;text-align:center;max-width:200px;padding:2px;font-family:-apple-system-body,ui-sans-serif,-apple-system,system-ui,"Segoe UI",Helvetica,"Apple Color Emoji",Arial,sans-serif,"Segoe UI Emoji","Segoe UI Symbol";font-size:12px;background:rgb(48, 48, 48);border:1px solid rgba(255, 255, 255, 0.15);border-radius:2px;pointer-events:none;z-index:100;}#chatgpt-mermaid-\_r_8ci\_ .flowchartTitleText{text-anchor:middle;font-size:18px;fill:rgb(237, 237, 237);}#chatgpt-mermaid-\_r_8ci\_ rect.text{fill:none;stroke-width:0;}#chatgpt-mermaid-\_r_8ci\_ .icon-shape,#chatgpt-mermaid-\_r_8ci\_ .image-shape{background-color:rgb(0, 0, 0);text-align:center;}#chatgpt-mermaid-\_r_8ci\_ .icon-shape p,#chatgpt-mermaid-\_r_8ci\_ .image-shape p{background-color:rgb(0, 0, 0);padding:2px;}#chatgpt-mermaid-\_r_8ci\_ .icon-shape .label rect,#chatgpt-mermaid-\_r_8ci\_ .image-shape .label rect{opacity:0.5;background-color:rgb(0, 0, 0);fill:rgb(0, 0, 0);}#chatgpt-mermaid-\_r_8ci\_ .label-icon{display:inline-block;height:1em;overflow:visible;vertical-align:-0.125em;}#chatgpt-mermaid-\_r_8ci\_ .node .label-icon path{fill:currentColor;stroke:revert;stroke-width:revert;}#chatgpt-mermaid-\_r_8ci\_ .node .neo-node{stroke:rgb(31, 78, 148);}#chatgpt-mermaid-\_r_8ci\_ [data-look="neo"].node rect,#chatgpt-mermaid-\_r_8ci\_ [data-look="neo"].cluster rect,#chatgpt-mermaid-\_r_8ci\_ [data-look="neo"].node polygon{stroke:url(#chatgpt-mermaid-\_r_8ci\_-gradient);filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\_r_8ci\_ [data-look="neo"].swimlane.cluster rect{filter:none;}#chatgpt-mermaid-\_r_8ci\_ [data-look="neo"].node path{stroke:url(#chatgpt-mermaid-\_r_8ci\_-gradient);stroke-width:1px;}#chatgpt-mermaid-\_r_8ci\_ [data-look="neo"].node .outer-path{filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\_r_8ci\_ [data-look="neo"].node .neo-line path{stroke:rgb(31, 78, 148);filter:none;}#chatgpt-mermaid-\_r_8ci\_ [data-look="neo"].node circle{stroke:url(#chatgpt-mermaid-\_r_8ci\_-gradient);filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\_r_8ci\_ [data-look="neo"].node circle .state-start{fill:#000000;}#chatgpt-mermaid-\_r_8ci\_ [data-look="neo"].icon-shape .icon{fill:url(#chatgpt-mermaid-\_r_8ci\_-gradient);filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\_r_8ci\_ [data-look="neo"].icon-shape .icon-neo path{stroke:url(#chatgpt-mermaid-\_r_8ci\_-gradient);filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\_r_8ci\_ .node text{font-size:14px;font-weight:600;letter-spacing:normal;fill:rgb(232, 232, 232);}#chatgpt-mermaid-\_r_8ci\_ .edgeLabels text{font-size:13px;font-weight:600;letter-spacing:-0.08px;fill:rgb(232, 232, 232);}#chatgpt-mermaid-\_r_8ci\_ .node tspan[font-weight="normal"],#chatgpt-mermaid-\_r_8ci\_ .edgeLabels tspan[font-weight="normal"]{font-weight:600;}#chatgpt-mermaid-\_r_8ci\_ .edgeLabel .label rect{opacity:1;rx:13px;ry:13px;fill:rgb(19, 19, 19);stroke:rgb(47, 47, 47);stroke-width:1px;}#chatgpt-mermaid-\_r_8ci\_ .node rect,#chatgpt-mermaid-\_r_8ci\_ .node circle,#chatgpt-mermaid-\_r_8ci\_ .node ellipse,#chatgpt-mermaid-\_r_8ci\_ .node polygon,#chatgpt-mermaid-\_r_8ci\_ .node path{fill:rgb(24, 24, 24);stroke:rgba(255, 255, 255, 0.1);stroke-width:1px;}#chatgpt-mermaid-\_r_8ci\_ .node rect{rx:16px;ry:16px;}#chatgpt-mermaid-\_r_8ci\_ .mermaid-decision .label-container{fill:rgb(19, 19, 19);stroke:rgb(47, 47, 47);stroke-dasharray:2,2;}#chatgpt-mermaid-\_r_8ci\_ .edgePaths .flowchart-link{stroke:rgb(175, 175, 175);stroke-width:1px;stroke-linecap:round;stroke-linejoin:round;}#chatgpt-mermaid-\_r_8ci\_ .marker{fill:rgb(175, 175, 175);stroke:rgb(175, 175, 175);}#chatgpt-mermaid-\_r_8ci\_ :root{--mermaid-font-family:-apple-system-body,ui-sans-serif,-apple-system,system-ui,"Segoe UI",Helvetica,"Apple Color Emoji",Arial,sans-serif,"Segoe UI Emoji","Segoe UI Symbol";}RESULT DELIVERYEXTERNAL INFERENCEEXECUTION PLANECONTROL PLANEDurable Object Stream HubR2 Event SegmentsR2 Result ObjectsResult ManifestOpenAIAnthropicGoogleExecution DispatcherCloudflare QueueInference Runner WorkerProvider AdapterTenant AuthenticationFederation DirectoryDurable Object PoolCoordinatorD1 Execution LedgerUser ApplicationWorkers API Gateway

The division of responsibilities is deliberate:

| Component            | Responsibility                         |
| -------------------- | -------------------------------------- |
| Workers API          | Public API and authentication          |
| Federation Directory | Resolve compatible pools               |
| Pool Durable Object  | Admission, selection and reservations  |
| D1                   | Execution ledger and queryable history |
| Queues               | Asynchronous dispatch                  |
| Runner Worker        | Execute provider requests              |
| Provider Adapter     | Normalize provider protocols           |
| Stream Hub           | Deliver live execution events          |
| R2                   | Durable results and event segments     |

Cloudflare Queues provide at-least-once delivery, so the dispatcher and runner must use the same execution identity and protect against duplicate dispatch.&#x20;

[image](https://www.google.com/s2/favicons?domain=https://developers.cloudflare.com\&sz=32)

Cloudflare Queues docs+1



Durable Objects support persistent coordination and WebSocket-based live delivery, including hibernation for idle connections.&#x20;

[image](https://www.google.com/s2/favicons?domain=https://developers.cloudflare.com\&sz=32)

Cloudflare Durable Objects docs+1



## 7. Getting the result back to the user

I would support two delivery modes from the beginning.

Mode A — Live streaming

Interactive

The client receives tokens or structured provider events as they arrive.

- POST inference request.
- Open streaming response.
- Receive incremental output.
- Receive terminal completion event.
- Persist the final result independently.

  Mode B — Durable asynchronous execution

  Recoverable

  The client receives a run identifier immediately and retrieves the result when ready.
- POST inference request.
- Receive HTTP 202 with `run_id`.
- Subscribe to execution events.
- Disconnect whenever necessary.
- Reconnect and resume from the last event.
- Fetch the final result independently.

I'd make asynchronous execution the underlying contract, with live streaming as an optional presentation of the same run.

### The actual API contract

Submission:

```
POST /v1/runs
Authorization: Bearer <tenant-token>
Idempotency-Key: <unique-key>
Content-Type: application/json
```

```
{
  "model": "provider-model-id",
  "provider": "openai",
  "input": [
    {
      "role": "user",
      "content": "Explain distributed execution."
    }
  ],
  "stream": true
}
```

Response:

```
{
  "run_id": "run_01...",
  "status": "accepted",
  "status_url": "/v1/runs/run_01...",
  "events_url": "/v1/runs/run_01.../events",
  "result_url": "/v1/runs/run_01.../result"
}
```

The user can then subscribe:

```
GET /v1/runs/run_01.../events
Accept: text/event-stream
Last-Event-ID: 42
```

Example event sequence:

```
id: 41
event: run.started
data: {"run_id":"run_01..."}

id: 42
event: response.delta
data: {"text":"Distributed execution..."}

id: 43
event: response.delta
data: {"text":" separates coordination..."}

id: 44
event: run.completed
data: {"result_url":"/v1/runs/run_01.../result"}
```

Then:

```
GET /v1/runs/run_01.../result
```

Returns the normalized final provider response.

This is an important distinction: the client isn't required to remain connected for the inference operation to finish.

### How we persist the output

I'd use immutable, sequenced event segments in R2.

```
tenants/
  tenant_A/
    runs/
      run_01/
        input.json
        events/
          000001.json
          000002.json
          000003.json
        result.json
        manifest.json
```

The manifest contains:

- Run identity.
- Provider and model.
- Input reference.
- Ordered event segments.
- Final result reference.
- Content checksums.
- Usage information.
- Terminal status.

R2's strong read-after-write consistency and conditional writes make this a useful artifact substrate.&#x20;

[image](https://www.google.com/s2/favicons?domain=https://developers.cloudflare.com\&sz=32)

Cloudflare R2 docs+1



The Stream Hub maintains the active subscriber connections and publishes new events. If the user reconnects, the event cursor identifies what they have already received.

We are separating event delivery from result durability.

That's the part I particularly want to preserve.

## 8. The actual request lifecycle, end to end

R2Stream HubProvider APIRunner WorkerQueuesPool Durable ObjectFederation RouterD1 Run LedgerWorkers GatewayR2Stream HubProvider APIRunner WorkerQueuesPool Durable ObjectFederation RouterD1 Run LedgerWorkers Gateway#chatgpt-mermaid-\_r_8e6\_{font-family:-apple-system-body,ui-sans-serif,-apple-system,system-ui,"Segoe UI",Helvetica,"Apple Color Emoji",Arial,sans-serif,"Segoe UI Emoji","Segoe UI Symbol";font-size:16px;fill:rgb(237, 237, 237);}@keyframes edge-animation-frame{from{stroke-dashoffset:0;}}@keyframes dash{to{stroke-dashoffset:0;}}#chatgpt-mermaid-\_r_8e6\_ .edge-animation-slow{stroke-dasharray:9,5!important;stroke-dashoffset:900;animation:dash 50s linear infinite;stroke-linecap:round;}#chatgpt-mermaid-\_r_8e6\_ .edge-animation-fast{stroke-dasharray:9,5!important;stroke-dashoffset:900;animation:dash 20s linear infinite;stroke-linecap:round;}#chatgpt-mermaid-\_r_8e6\_ .error-icon{fill:rgb(48, 48, 48);}#chatgpt-mermaid-\_r_8e6\_ .error-text{fill:rgb(237, 237, 237);stroke:rgb(237, 237, 237);}#chatgpt-mermaid-\_r_8e6\_ .edge-thickness-normal{stroke-width:1px;}#chatgpt-mermaid-\_r_8e6\_ .edge-thickness-thick{stroke-width:3.5px;}#chatgpt-mermaid-\_r_8e6\_ .edge-pattern-solid{stroke-dasharray:0;}#chatgpt-mermaid-\_r_8e6\_ .edge-thickness-invisible{stroke-width:0;fill:none;}#chatgpt-mermaid-\_r_8e6\_ .edge-pattern-dashed{stroke-dasharray:3;}#chatgpt-mermaid-\_r_8e6\_ .edge-pattern-dotted{stroke-dasharray:2;}#chatgpt-mermaid-\_r_8e6\_ .marker{fill:rgb(175, 175, 175);stroke:rgb(175, 175, 175);}#chatgpt-mermaid-\_r_8e6\_ .marker.cross{stroke:rgb(175, 175, 175);}#chatgpt-mermaid-\_r_8e6\_ svg{font-family:-apple-system-body,ui-sans-serif,-apple-system,system-ui,"Segoe UI",Helvetica,"Apple Color Emoji",Arial,sans-serif,"Segoe UI Emoji","Segoe UI Symbol";font-size:16px;}#chatgpt-mermaid-\_r_8e6\_ p{margin:0;}#chatgpt-mermaid-\_r_8e6\_ .actor{stroke:rgb(31, 78, 148);fill:rgb(9, 23, 44);stroke-width:1;}#chatgpt-mermaid-\_r_8e6\_ rect.actor.outer-path[data-look="neo"]{filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\_r_8e6\_ rect.note[data-look="neo"]{stroke:rgb(58, 132, 63);fill:rgb(48, 48, 48);filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\_r_8e6\_ text.actor>tspan{fill:rgb(237, 237, 237);stroke:none;}#chatgpt-mermaid-\_r_8e6\_ .actor-line{stroke:rgb(175, 175, 175);}#chatgpt-mermaid-\_r_8e6\_ .innerArc{stroke-width:1.5;stroke-dasharray:none;}#chatgpt-mermaid-\_r_8e6\_ .messageLine0{stroke-width:1.5;stroke-dasharray:none;stroke:rgb(175, 175, 175);}#chatgpt-mermaid-\_r_8e6\_ .messageLine1{stroke-width:1.5;stroke-dasharray:2,2;stroke:rgb(175, 175, 175);}#chatgpt-mermaid-\_r_8e6\_ [id$="-arrowhead"] path{fill:rgb(175, 175, 175);stroke:rgb(175, 175, 175);}#chatgpt-mermaid-\_r_8e6\_ .sequenceNumber{fill:#505050;}#chatgpt-mermaid-\_r_8e6\_ [id$="-sequencenumber"]{fill:rgb(175, 175, 175);}#chatgpt-mermaid-\_r_8e6\_ [id$="-crosshead"] path{fill:rgb(175, 175, 175);stroke:rgb(175, 175, 175);}#chatgpt-mermaid-\_r_8e6\_ .messageText{fill:rgb(237, 237, 237);stroke:none;}#chatgpt-mermaid-\_r_8e6\_ .labelBox{stroke:rgba(255, 255, 255, 0.15);fill:rgb(0, 0, 0);filter:none;}#chatgpt-mermaid-\_r_8e6\_ .labelText,#chatgpt-mermaid-\_r_8e6\_ .labelText>tspan{fill:rgb(237, 237, 237);stroke:none;}#chatgpt-mermaid-\_r_8e6\_ .loopText,#chatgpt-mermaid-\_r_8e6\_ .loopText>tspan{fill:rgb(237, 237, 237);stroke:none;}#chatgpt-mermaid-\_r_8e6\_ .sectionTitle,#chatgpt-mermaid-\_r_8e6\_ .sectionTitle>tspan{fill:rgb(237, 237, 237);stroke:none;}#chatgpt-mermaid-\_r_8e6\_ .loopLine{stroke-width:2px;stroke-dasharray:2,2;stroke:rgba(255, 255, 255, 0.15);fill:rgba(255, 255, 255, 0.15);}#chatgpt-mermaid-\_r_8e6\_ .note{stroke:rgb(58, 132, 63);fill:rgb(48, 48, 48);}#chatgpt-mermaid-\_r_8e6\_ .noteText,#chatgpt-mermaid-\_r_8e6\_ .noteText>tspan{fill:rgb(237, 237, 237);stroke:none;font-weight:normal;}#chatgpt-mermaid-\_r_8e6\_ .activation0{fill:rgb(48, 48, 48);stroke:hsl(0, 0%, 8.8235294118%);}#chatgpt-mermaid-\_r_8e6\_ .activation1{fill:rgb(48, 48, 48);stroke:hsl(0, 0%, 8.8235294118%);}#chatgpt-mermaid-\_r_8e6\_ .activation2{fill:rgb(48, 48, 48);stroke:hsl(0, 0%, 8.8235294118%);}#chatgpt-mermaid-\_r_8e6\_ .actorPopupMenu{position:absolute;}#chatgpt-mermaid-\_r_8e6\_ .actorPopupMenuPanel{position:absolute;fill:rgb(9, 23, 44);box-shadow:0px 8px 16px 0px rgba(0,0,0,0.2);filter:drop-shadow(3px 5px 2px rgb(0 0 0 / 0.4));}#chatgpt-mermaid-\_r_8e6\_ .actor-man circle,#chatgpt-mermaid-\_r_8e6\_ line{fill:rgb(9, 23, 44);stroke-width:2px;}#chatgpt-mermaid-\_r_8e6\_ g rect.rect{filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));stroke:rgb(31, 78, 148);}#chatgpt-mermaid-\_r_8e6\_ .node .neo-node{stroke:rgb(31, 78, 148);}#chatgpt-mermaid-\_r_8e6\_ [data-look="neo"].node rect,#chatgpt-mermaid-\_r_8e6\_ [data-look="neo"].cluster rect,#chatgpt-mermaid-\_r_8e6\_ [data-look="neo"].node polygon{stroke:url(#chatgpt-mermaid-\_r_8e6\_-gradient);filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\_r_8e6\_ [data-look="neo"].swimlane.cluster rect{filter:none;}#chatgpt-mermaid-\_r_8e6\_ [data-look="neo"].node path{stroke:url(#chatgpt-mermaid-\_r_8e6\_-gradient);stroke-width:1px;}#chatgpt-mermaid-\_r_8e6\_ [data-look="neo"].node .outer-path{filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\_r_8e6\_ [data-look="neo"].node .neo-line path{stroke:rgb(31, 78, 148);filter:none;}#chatgpt-mermaid-\_r_8e6\_ [data-look="neo"].node circle{stroke:url(#chatgpt-mermaid-\_r_8e6\_-gradient);filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\_r_8e6\_ [data-look="neo"].node circle .state-start{fill:#000000;}#chatgpt-mermaid-\_r_8e6\_ [data-look="neo"].icon-shape .icon{fill:url(#chatgpt-mermaid-\_r_8e6\_-gradient);filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\_r_8e6\_ [data-look="neo"].icon-shape .icon-neo path{stroke:url(#chatgpt-mermaid-\_r_8e6\_-gradient);filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\_r_8e6\_ :root{--mermaid-font-family:-apple-system-body,ui-sans-serif,-apple-system,system-ui,"Segoe UI",Helvetica,"Apple Color Emoji",Arial,sans-serif,"Segoe UI Emoji","Segoe UI Symbol";}loop[Provider streaming]UserPOST /v1/runs1Authenticate tenant2Create idempotent run3Resolve requested workload4Request shard reservation5Select eligible shard6Reservation confirmed7Commit reservation and dispatch intent8Dispatch run reference9202 Accepted + run_id10Deliver run11Claim execution12Fetch input13Resolve tenant credential14Inference request15Output event16Publish event17Persist event segment18Stream event19Terminal response20Store final result and manifest21Commit terminal outcome22Release reservation23Publish completion24run.completed25User

One implementation detail: I would use a transactional outbox around run creation and dispatch intent, so a committed run cannot simply disappear between the database write and queue publication.

The queue carries only the run reference. The runner retrieves the input and credential through authorized interfaces.

If the browser disconnects, the runner continues. If a queue message is delivered twice, the execution claim prevents a duplicate attempt.

If a provider times out after potentially accepting a request, the run becomes `UNKNOWN` until reconciled. We don't blindly submit the same paid inference request again.

That last behavior is inherited from GALX's execution-authority philosophy, not an arbitrary restriction.&#x20;

[image](https://www.google.com/s2/favicons?domain=https://github.com\&sz=32)

GitHub+1



# 9. Exact Cloudflare component allocation

This is the implementation I'd actually commit to for the first version.

| Cloudflare component | HEAV3NS responsibility                                         |
| -------------------- | -------------------------------------------------------------- |
| Workers              | API gateway, provider adapters, execution runner               |
| Durable Objects      | Pool coordinators, reservations, stream hubs                   |
| D1                   | Tenant registry, shards, pools, run ledger, idempotency, usage |
| Queues               | Execution dispatch and recovery                                |
| R2                   | Inputs, event segments, final results, manifests               |
| Workers Secrets      | Platform encryption root and service credentials               |

A small but important design choice: customer API keys should be encrypted before entering D1, using tenant-bound authenticated encryption. Workers Secrets holds the encryption root, not a shared collection of customer plaintext credentials.

D1 is the queryable system of record. Durable Objects own live coordination and reservations. R2 owns large durable payloads.

Workflows can be introduced later for genuinely multi-stage, long-running agent workflows. I wouldn't make them mandatory for a simple provider inference request. Their own persisted-state and payload limits make keeping large results in R2 particularly sensible.&#x20;

[image](https://www.google.com/s2/favicons?domain=https://developers.cloudflare.com\&sz=32)

Cloudflare Workflows docs+1



## 10. What we're deliberately NOT building yet

This is important for controlling scope.

Initial scope

- Multiple inference providers.
- Customer-owned API keys.
- Shard registration.
- Capability discovery.
- Workload pools.
- Federated routing.
- Concurrent admission and reservations.
- Streaming inference.
- Durable results.
- Usage attribution.
- Reconnection and result retrieval.

Not yet:

- Local model inference.
- Kubernetes.
- Physical worker federation.
- Customer-hosted execution agents.
- Automatic agent tool execution.
- Autonomous multi-agent swarms.
- Provider billing or wholesale inference.
- A customer-facing infrastructure marketplace.

Tool calls can be returned as structured provider output, but HEAV3NS doesn't need to execute them in this initial implementation.

That gives us a clean, independently testable inference execution product.

## 11. The implementation sequence

I'd build it in this order:

1. Provider adapters

   Normalize authentication, request formats, streaming events, response formats, usage and provider errors.
2. Shard registry

   Register, validate, encrypt, revoke and discover customer provider connections.
3. Pool coordinator

   Implement capability matching, shard selection, reservations, concurrency and cooldowns.
4. Federation router

   Resolve tenant workloads to the appropriate pool and apply explicit routing policies.
5. Execution runs

   Implement durable identities, idempotency, queue dispatch, execution claims and terminal settlement.
6. Result delivery

   Implement streaming, event persistence, R2 manifests, reconnect and result retrieval.
7. Developer API and console

   Expose a consistent API, SDK, provider management, run history and usage visibility.

## 12. Acceptance criteria

I would give your teacher/student harness these tests:

| Test                   | Expected behavior                           |
| ---------------------- | ------------------------------------------- |
| One provider, one key  | Successful inference and result retrieval   |
| Multiple keys          | Correct shard selection                     |
| Multiple providers     | Correct pool selection                      |
| Unsupported model      | Explicit capability rejection               |
| Provider rate limit    | Shard cooldown                              |
| Duplicate submission   | Original run returned                       |
| Concurrent submissions | Reservations respected                      |
| Browser disconnect     | Execution continues                         |
| Browser reconnect      | Missing events replayed                     |
| Runner restart         | Durable run recovered or classified unknown |
| Provider timeout       | No unsafe duplicate inference               |
| Tenant boundary test   | No cross-tenant credential or result access |
| Result persistence     | Final output independently retrievable      |
| Usage attribution      | Correct tenant, provider, model and run     |

# 13. The architecture in one picture

This is the shape I'd use as the north-star diagram for the project.

\#chatgpt-mermaid-\_r_8f0\_{font-family:-apple-system-body,ui-sans-serif,-apple-system,system-ui,"Segoe UI",Helvetica,"Apple Color Emoji",Arial,sans-serif,"Segoe UI Emoji","Segoe UI Symbol";font-size:16px;fill:rgb(237, 237, 237);}@keyframes edge-animation-frame{from{stroke-dashoffset:0;}}@keyframes dash{to{stroke-dashoffset:0;}}#chatgpt-mermaid-\_r_8f0\_ .edge-animation-slow{stroke-dasharray:9,5!important;stroke-dashoffset:900;animation:dash 50s linear infinite;stroke-linecap:round;}#chatgpt-mermaid-\_r_8f0\_ .edge-animation-fast{stroke-dasharray:9,5!important;stroke-dashoffset:900;animation:dash 20s linear infinite;stroke-linecap:round;}#chatgpt-mermaid-\_r_8f0\_ .error-icon{fill:rgb(48, 48, 48);}#chatgpt-mermaid-\_r_8f0\_ .error-text{fill:rgb(237, 237, 237);stroke:rgb(237, 237, 237);}#chatgpt-mermaid-\_r_8f0\_ .edge-thickness-normal{stroke-width:1px;}#chatgpt-mermaid-\_r_8f0\_ .edge-thickness-thick{stroke-width:3.5px;}#chatgpt-mermaid-\_r_8f0\_ .edge-pattern-solid{stroke-dasharray:0;}#chatgpt-mermaid-\_r_8f0\_ .edge-thickness-invisible{stroke-width:0;fill:none;}#chatgpt-mermaid-\_r_8f0\_ .edge-pattern-dashed{stroke-dasharray:3;}#chatgpt-mermaid-\_r_8f0\_ .edge-pattern-dotted{stroke-dasharray:2;}#chatgpt-mermaid-\_r_8f0\_ .marker{fill:rgb(175, 175, 175);stroke:rgb(175, 175, 175);}#chatgpt-mermaid-\_r_8f0\_ .marker.cross{stroke:rgb(175, 175, 175);}#chatgpt-mermaid-\_r_8f0\_ svg{font-family:-apple-system-body,ui-sans-serif,-apple-system,system-ui,"Segoe UI",Helvetica,"Apple Color Emoji",Arial,sans-serif,"Segoe UI Emoji","Segoe UI Symbol";font-size:16px;}#chatgpt-mermaid-\_r_8f0\_ p{margin:0;}#chatgpt-mermaid-\_r_8f0\_ .label{font-family:-apple-system-body,ui-sans-serif,-apple-system,system-ui,"Segoe UI",Helvetica,"Apple Color Emoji",Arial,sans-serif,"Segoe UI Emoji","Segoe UI Symbol";color:rgb(237, 237, 237);}#chatgpt-mermaid-\_r_8f0\_ .cluster-label text{fill:rgb(237, 237, 237);}#chatgpt-mermaid-\_r_8f0\_ .cluster-label span{color:rgb(237, 237, 237);}#chatgpt-mermaid-\_r_8f0\_ .cluster-label span p{background-color:transparent;}#chatgpt-mermaid-\_r_8f0\_ .label text,#chatgpt-mermaid-\_r_8f0\_ span{fill:rgb(237, 237, 237);color:rgb(237, 237, 237);}#chatgpt-mermaid-\_r_8f0\_ .node rect,#chatgpt-mermaid-\_r_8f0\_ .node circle,#chatgpt-mermaid-\_r_8f0\_ .node ellipse,#chatgpt-mermaid-\_r_8f0\_ .node polygon,#chatgpt-mermaid-\_r_8f0\_ .node path{fill:rgb(9, 23, 44);stroke:rgb(31, 78, 148);stroke-width:1px;}#chatgpt-mermaid-\_r_8f0\_ .rough-node .label text,#chatgpt-mermaid-\_r_8f0\_ .node .label text,#chatgpt-mermaid-\_r_8f0\_ .image-shape .label,#chatgpt-mermaid-\_r_8f0\_ .icon-shape .label{text-anchor:middle;}#chatgpt-mermaid-\_r_8f0\_ .node .katex path{fill:#000;stroke:#000;stroke-width:1px;}#chatgpt-mermaid-\_r_8f0\_ .rough-node .label,#chatgpt-mermaid-\_r_8f0\_ .node .label,#chatgpt-mermaid-\_r_8f0\_ .image-shape .label,#chatgpt-mermaid-\_r_8f0\_ .icon-shape .label{text-align:center;}#chatgpt-mermaid-\_r_8f0\_ .node.clickable{cursor:pointer;}#chatgpt-mermaid-\_r_8f0\_ .root .anchor path{fill:rgb(175, 175, 175)!important;stroke-width:0;stroke:rgb(175, 175, 175);}#chatgpt-mermaid-\_r_8f0\_ .arrowheadPath{fill:rgb(175, 175, 175);}#chatgpt-mermaid-\_r_8f0\_ .edgePath .path{stroke:rgb(175, 175, 175);stroke-width:1px;}#chatgpt-mermaid-\_r_8f0\_ .flowchart-link{stroke:rgb(175, 175, 175);fill:none;}#chatgpt-mermaid-\_r_8f0\_ .edgeLabel{background-color:rgb(0, 0, 0);text-align:center;}#chatgpt-mermaid-\_r_8f0\_ .edgeLabel p{background-color:rgb(0, 0, 0);}#chatgpt-mermaid-\_r_8f0\_ .edgeLabel rect{opacity:0.5;background-color:rgb(0, 0, 0);fill:rgb(0, 0, 0);}#chatgpt-mermaid-\_r_8f0\_ .labelBkg{background-color:rgba(0, 0, 0, 0.5);}#chatgpt-mermaid-\_r_8f0\_ .cluster rect{fill:rgb(48, 48, 48);stroke:rgba(255, 255, 255, 0.15);stroke-width:1px;}#chatgpt-mermaid-\_r_8f0\_ .cluster text{fill:rgb(237, 237, 237);}#chatgpt-mermaid-\_r_8f0\_ .cluster span{color:rgb(237, 237, 237);}#chatgpt-mermaid-\_r_8f0\_ div.mermaidTooltip{position:absolute;text-align:center;max-width:200px;padding:2px;font-family:-apple-system-body,ui-sans-serif,-apple-system,system-ui,"Segoe UI",Helvetica,"Apple Color Emoji",Arial,sans-serif,"Segoe UI Emoji","Segoe UI Symbol";font-size:12px;background:rgb(48, 48, 48);border:1px solid rgba(255, 255, 255, 0.15);border-radius:2px;pointer-events:none;z-index:100;}#chatgpt-mermaid-\_r_8f0\_ .flowchartTitleText{text-anchor:middle;font-size:18px;fill:rgb(237, 237, 237);}#chatgpt-mermaid-\_r_8f0\_ rect.text{fill:none;stroke-width:0;}#chatgpt-mermaid-\_r_8f0\_ .icon-shape,#chatgpt-mermaid-\_r_8f0\_ .image-shape{background-color:rgb(0, 0, 0);text-align:center;}#chatgpt-mermaid-\_r_8f0\_ .icon-shape p,#chatgpt-mermaid-\_r_8f0\_ .image-shape p{background-color:rgb(0, 0, 0);padding:2px;}#chatgpt-mermaid-\_r_8f0\_ .icon-shape .label rect,#chatgpt-mermaid-\_r_8f0\_ .image-shape .label rect{opacity:0.5;background-color:rgb(0, 0, 0);fill:rgb(0, 0, 0);}#chatgpt-mermaid-\_r_8f0\_ .label-icon{display:inline-block;height:1em;overflow:visible;vertical-align:-0.125em;}#chatgpt-mermaid-\_r_8f0\_ .node .label-icon path{fill:currentColor;stroke:revert;stroke-width:revert;}#chatgpt-mermaid-\_r_8f0\_ .node .neo-node{stroke:rgb(31, 78, 148);}#chatgpt-mermaid-\_r_8f0\_ [data-look="neo"].node rect,#chatgpt-mermaid-\_r_8f0\_ [data-look="neo"].cluster rect,#chatgpt-mermaid-\_r_8f0\_ [data-look="neo"].node polygon{stroke:url(#chatgpt-mermaid-\_r_8f0\_-gradient);filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\_r_8f0\_ [data-look="neo"].swimlane.cluster rect{filter:none;}#chatgpt-mermaid-\_r_8f0\_ [data-look="neo"].node path{stroke:url(#chatgpt-mermaid-\_r_8f0\_-gradient);stroke-width:1px;}#chatgpt-mermaid-\_r_8f0\_ [data-look="neo"].node .outer-path{filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\_r_8f0\_ [data-look="neo"].node .neo-line path{stroke:rgb(31, 78, 148);filter:none;}#chatgpt-mermaid-\_r_8f0\_ [data-look="neo"].node circle{stroke:url(#chatgpt-mermaid-\_r_8f0\_-gradient);filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\_r_8f0\_ [data-look="neo"].node circle .state-start{fill:#000000;}#chatgpt-mermaid-\_r_8f0\_ [data-look="neo"].icon-shape .icon{fill:url(#chatgpt-mermaid-\_r_8f0\_-gradient);filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\_r_8f0\_ [data-look="neo"].icon-shape .icon-neo path{stroke:url(#chatgpt-mermaid-\_r_8f0\_-gradient);filter:drop-shadow( 1px 2px 2px rgba(185,185,185,1));}#chatgpt-mermaid-\_r_8f0\_ .node text{font-size:14px;font-weight:600;letter-spacing:normal;fill:rgb(232, 232, 232);}#chatgpt-mermaid-\_r_8f0\_ .edgeLabels text{font-size:13px;font-weight:600;letter-spacing:-0.08px;fill:rgb(232, 232, 232);}#chatgpt-mermaid-\_r_8f0\_ .node tspan[font-weight="normal"],#chatgpt-mermaid-\_r_8f0\_ .edgeLabels tspan[font-weight="normal"]{font-weight:600;}#chatgpt-mermaid-\_r_8f0\_ .edgeLabel .label rect{opacity:1;rx:13px;ry:13px;fill:rgb(19, 19, 19);stroke:rgb(47, 47, 47);stroke-width:1px;}#chatgpt-mermaid-\_r_8f0\_ .node rect,#chatgpt-mermaid-\_r_8f0\_ .node circle,#chatgpt-mermaid-\_r_8f0\_ .node ellipse,#chatgpt-mermaid-\_r_8f0\_ .node polygon,#chatgpt-mermaid-\_r_8f0\_ .node path{fill:rgb(24, 24, 24);stroke:rgba(255, 255, 255, 0.1);stroke-width:1px;}#chatgpt-mermaid-\_r_8f0\_ .node rect{rx:16px;ry:16px;}#chatgpt-mermaid-\_r_8f0\_ .mermaid-decision .label-container{fill:rgb(19, 19, 19);stroke:rgb(47, 47, 47);stroke-dasharray:2,2;}#chatgpt-mermaid-\_r_8f0\_ .edgePaths .flowchart-link{stroke:rgb(175, 175, 175);stroke-width:1px;stroke-linecap:round;stroke-linejoin:round;}#chatgpt-mermaid-\_r_8f0\_ .marker{fill:rgb(175, 175, 175);stroke:rgb(175, 175, 175);}#chatgpt-mermaid-\_r_8f0\_ :root{--mermaid-font-family:-apple-system-body,ui-sans-serif,-apple-system,system-ui,"Segoe UI",Helvetica,"Apple Color Emoji",Arial,sans-serif,"Segoe UI Emoji","Segoe UI Symbol";}RESULT AND STATE PLANEEXTERNAL INTELLIGENCEEXECUTION PLANETENANT-OWNED SHARD REGISTRYHEAV3NS FEDERATIONCLOUDFLARE EDGED1 Run LedgerDurable Object CoordinationLive Stream HubR2 Result RepositoryOpenAI APIAnthropic APIGoogle APIAdmission and LeaseTask DispatcherInference RunnerResponse NormalizerProvider Shard AProvider Shard BProvider Shard CProvider Shard DPool DirectoryReasoning PoolFast PoolCode PoolWorkers APITenant IdentityHEAV3NS Users / SDKs

## My actual conclusion

I think this solves the missing piece in our previous architecture.

We now have three distinct planes:

1. Control plane: Identity, configuration, provider connections, shards, pools and federation.
2. Execution plane: Admission, reservations, provider dispatch, inference and response normalization.
3. Durability and delivery plane: Execution ledger, event journal, final artifacts and user retrieval.

The third plane is what makes this a real product instead of merely an API proxy.

And the best part is that the original GALX concepts survive. We're not throwing away the shard/pool/federation architecture. We're changing what those abstractions own and where they execute.

The OptiPlexes are officially unnecessary for V1. The intelligence is BYOK. The federation is virtual. The results live in R2. 🥦

I'd call this the HEAV3NS Federated Inference Fabric, and make the durable execution run the central abstraction around which everything else is organized.