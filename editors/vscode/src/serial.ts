export class Serial {
	private tail: Promise<void> = Promise.resolve();

	run(work: () => Promise<void>): Promise<void> {
		const started = this.tail.then(work);
		this.tail = started.then(
			() => undefined,
			() => undefined,
		);
		return started;
	}
}
