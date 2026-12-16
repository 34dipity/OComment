import { runRegistered } from "../harness";

import "./extension.test";

export function run(): Promise<void> {
	return runRegistered();
}
