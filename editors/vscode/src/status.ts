export const DIAGNOSTIC_SOURCE = "ocomment";

export type ServerState =
	| "running"
	| "starting"
	| "stopped"
	| "unavailable"
	| "disabled";

export interface SourcedDiagnostic {
	readonly source?: string | undefined;
}

export type DiagnosticEntry = readonly [unknown, readonly SourcedDiagnostic[]];

export interface StatusItem {
	text: string;
	tooltip?: unknown;
	command?: unknown;
	show(): void;
	hide(): void;
}

export function countOwned(entries: readonly DiagnosticEntry[]): number {
	let total = 0;
	for (const [, diagnostics] of entries) {
		for (const diagnostic of diagnostics) {
			if (diagnostic.source === DIAGNOSTIC_SOURCE) {
				total += 1;
			}
		}
	}
	return total;
}

export class CommentStatus {
	private readonly item: StatusItem;

	constructor(item: StatusItem) {
		this.item = item;
	}

	update(state: ServerState, entries: readonly DiagnosticEntry[]): void {
		if (state === "disabled") {
			this.item.hide();
			return;
		}
		this.item.command = "ocomment.showOutput";
		switch (state) {
			case "starting":
				this.item.text = "$(loading~spin) OComment";
				this.item.tooltip = "OComment is starting.";
				break;
			case "stopped":
				this.item.text = "$(circle-slash) OComment";
				this.item.tooltip =
					"The OComment server is not running. Run “OComment: Restart server” to start it again.";
				break;
			case "unavailable":
				this.item.text = "$(warning) OComment";
				this.item.tooltip =
					"The ocomment executable was not found. Install it, or set ocomment.path.";
				break;
			case "running": {
				const count = countOwned(entries);
				this.item.text = `$(comment) ${String(count)}`;
				this.item.tooltip = `${String(count)} removable ${
					count === 1 ? "comment" : "comments"
				} in the open files. Click to show the OComment output.`;
				break;
			}
		}
		this.item.show();
	}
}
