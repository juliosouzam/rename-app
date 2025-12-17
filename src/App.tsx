import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import {
	FileText,
	Folder,
	FolderOutput,
	Play,
	RotateCcw,
	Square,
} from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Textarea } from "@/components/ui/textarea";

interface Config {
	id: number;
	monitor_folder: string;
	output_folder: string;
	prefix: string;
	start_number: number;
	current_number: number;
}

interface RenamedFile {
	id: number;
	original_name: string;
	new_name: string;
	original_path: string;
	new_path: string;
	renamed_at: string;
}

interface LogEntry {
	id: number;
	log_type: string;
	message: string;
	created_at: string;
}

function App() {
	const [monitorFolder, setMonitorFolder] = useState("");
	const [outputFolder, setOutputFolder] = useState("");
	const [prefix, setPrefix] = useState("");
	const [startNumber, setStartNumber] = useState("1");
	const [currentNumber, setCurrentNumber] = useState("1");
	const [logs, setLogs] = useState(
		"[INFO] Aguardando configuração...\n[INFO] Selecione as pastas e configure o prefixo para iniciar.",
	);
	const [isRunning, setIsRunning] = useState(false);
	const [recentFiles, setRecentFiles] = useState<RenamedFile[]>([]);
	const [previewNumber, setPreviewNumber] = useState("01");

	// Load initial config
	const loadConfig = useCallback(async () => {
		try {
			const config = await invoke<Config>("get_config");
			setMonitorFolder(config.monitor_folder);
			setOutputFolder(config.output_folder);
			setPrefix(config.prefix);
			setStartNumber(config.start_number.toString());
			setCurrentNumber(config.current_number.toString());

			// Update preview
			const formatted = await invoke<string>("format_preview_number", {
				number: config.current_number,
			});
			setPreviewNumber(formatted);
		} catch (error) {
			console.error("Erro ao carregar configuração:", error);
		}
	}, []);

	// Load recent files
	const loadRecentFiles = useCallback(async () => {
		try {
			const files = await invoke<RenamedFile[]>("get_recent_files", {
				limit: 10,
			});
			setRecentFiles(files);
		} catch (error) {
			console.error("Erro ao carregar arquivos recentes:", error);
		}
	}, []);

	// Load logs
	const loadLogs = useCallback(async () => {
		try {
			const logEntries = await invoke<LogEntry[]>("get_logs", { limit: 50 });
			const formattedLogs = logEntries
				.reverse()
				.map((log) => `[${log.log_type}] ${log.created_at} - ${log.message}`)
				.join("\n");
			setLogs(
				formattedLogs ||
					"[INFO] Aguardando configuração...\n[INFO] Selecione as pastas e configure o prefixo para iniciar.",
			);
		} catch (error) {
			console.error("Erro ao carregar logs:", error);
		}
	}, []);

	// Check monitoring status
	const checkMonitoringStatus = useCallback(async () => {
		try {
			const status = await invoke<boolean>("is_monitoring");
			setIsRunning(status);
		} catch (error) {
			console.error("Erro ao verificar status:", error);
		}
	}, []);

	// Initialize
	useEffect(() => {
		loadConfig();
		loadRecentFiles();
		loadLogs();
		checkMonitoringStatus();
	}, [loadConfig, loadRecentFiles, loadLogs, checkMonitoringStatus]);

	// Listen for events
	useEffect(() => {
		const unlistenFileRenamed = listen<{ renamed_file: RenamedFile }>(
			"file-renamed",
			async (event) => {
				setRecentFiles((prev) => [
					event.payload.renamed_file,
					...prev.slice(0, 9),
				]);
				// Reload config to get updated current_number
				await loadConfig();
			},
		);

		const unlistenLog = listen<{ log_type: string; message: string }>(
			"log",
			(event) => {
				const timestamp = new Date().toLocaleString("pt-BR");
				setLogs(
					(prev) =>
						`${prev}\n[${event.payload.log_type}] ${timestamp} - ${event.payload.message}`,
				);
			},
		);

		const unlistenError = listen<{ error: string }>(
			"watcher-error",
			(event) => {
				const timestamp = new Date().toLocaleString("pt-BR");
				setLogs(
					(prev) => `${prev}\n[ERROR] ${timestamp} - ${event.payload.error}`,
				);
			},
		);

		return () => {
			unlistenFileRenamed.then((fn) => fn());
			unlistenLog.then((fn) => fn());
			unlistenError.then((fn) => fn());
		};
	}, [loadConfig]);

	// Update preview when current number changes
	useEffect(() => {
		const updatePreview = async () => {
			try {
				const num = parseInt(currentNumber, 10) || 1;
				const formatted = await invoke<string>("format_preview_number", {
					number: num,
				});
				setPreviewNumber(formatted);
			} catch (error) {
				console.error("Erro ao formatar número:", error);
			}
		};
		updatePreview();
	}, [currentNumber]);

	// Save config when values change
	const saveConfig = async () => {
		try {
			await invoke("save_config", {
				config: {
					id: 1,
					monitor_folder: monitorFolder,
					output_folder: outputFolder,
					prefix: prefix,
					start_number: parseInt(startNumber, 10) || 1,
					current_number: parseInt(currentNumber, 10) || 1,
				},
			});
		} catch (error) {
			console.error("Erro ao salvar configuração:", error);
		}
	};

	// Auto-save config on changes
	useEffect(() => {
		const timeout = setTimeout(() => {
			if (monitorFolder || outputFolder || prefix) {
				saveConfig();
			}
		}, 500);
		return () => clearTimeout(timeout);
	}, [monitorFolder, outputFolder, prefix, saveConfig]);

	const handleSelectMonitorFolder = async () => {
		try {
			const selected = await open({
				directory: true,
				multiple: false,
				title: "Selecione a pasta de monitoramento",
			});
			if (selected) {
				setMonitorFolder(selected as string);
			}
		} catch (error) {
			console.error("Erro ao selecionar pasta:", error);
		}
	};

	const handleSelectOutputFolder = async () => {
		try {
			const selected = await open({
				directory: true,
				multiple: false,
				title: "Selecione a pasta de saída",
			});
			if (selected) {
				setOutputFolder(selected as string);
			}
		} catch (error) {
			console.error("Erro ao selecionar pasta:", error);
		}
	};

	const handleReset = async () => {
		try {
			await invoke("reset_counter", {
				startNumber: parseInt(startNumber, 10) || 1,
			});
			setCurrentNumber(startNumber);
			const timestamp = new Date().toLocaleString("pt-BR");
			setLogs(
				(prev) =>
					`${prev}\n[INFO] ${timestamp} - Contador resetado para ${startNumber}`,
			);
		} catch (error) {
			console.error("Erro ao resetar contador:", error);
		}
	};

	const handleStart = async () => {
		try {
			if (isRunning) {
				await invoke("stop_monitoring");
				setIsRunning(false);
			} else {
				if (!monitorFolder) {
					const timestamp = new Date().toLocaleString("pt-BR");
					setLogs(
						(prev) =>
							`${prev}\n[ERROR] ${timestamp} - Selecione uma pasta de monitoramento`,
					);
					return;
				}
				await invoke("start_monitoring");
				setIsRunning(true);
			}
		} catch (error) {
			console.error("Erro ao alternar monitoramento:", error);
			const timestamp = new Date().toLocaleString("pt-BR");
			setLogs((prev) => `${prev}\n[ERROR] ${timestamp} - ${error}`);
		}
	};

	return (
		<div className="min-h-screen bg-[var(--background)] p-4 pb-8">
			<div className="mx-auto max-w-md space-y-4">
				{/* Header */}
				<header className="text-center py-4">
					<div className="flex items-center justify-center gap-2 mb-2">
						<FileText className="h-8 w-8 text-[var(--primary)]" />
						<h1 className="text-2xl font-bold text-[var(--foreground)]">
							Renomeador de Arquivos
						</h1>
					</div>
					<p className="text-sm text-[var(--muted-foreground)]">
						Configure e monitore a renomeação automática
					</p>
				</header>

				{/* Configuration Card */}
				<Card className="border border-[var(--border)] shadow-md">
					<CardHeader className="pb-4">
						<CardTitle className="text-lg flex items-center gap-2">
							<Folder className="h-5 w-5" />
							Configuração
						</CardTitle>
					</CardHeader>
					<CardContent className="space-y-4">
						{/* Monitor Folder */}
						<div className="space-y-2">
							<Label htmlFor="monitor" className="text-sm font-medium">
								Pasta de Monitoramento
							</Label>
							<div className="flex gap-2">
								<Input
									id="monitor"
									placeholder="/caminho/para/monitorar"
									value={monitorFolder}
									onChange={(e) => setMonitorFolder(e.target.value)}
									className="flex-1"
								/>
								<Button
									variant="outline"
									size="icon"
									className="shrink-0"
									onClick={handleSelectMonitorFolder}
								>
									<Folder className="h-4 w-4" />
								</Button>
							</div>
						</div>

						{/* Output Folder */}
						<div className="space-y-2">
							<Label htmlFor="output" className="text-sm font-medium">
								Pasta de Saída (vazio = mesma pasta)
							</Label>
							<div className="flex gap-2">
								<Input
									id="output"
									placeholder="/caminho/para/saida"
									value={outputFolder}
									onChange={(e) => setOutputFolder(e.target.value)}
									className="flex-1"
								/>
								<Button
									variant="outline"
									size="icon"
									className="shrink-0"
									onClick={handleSelectOutputFolder}
								>
									<FolderOutput className="h-4 w-4" />
								</Button>
							</div>
						</div>

						{/* Prefix */}
						<div className="space-y-2">
							<Label htmlFor="prefix" className="text-sm font-medium">
								Prefixo
							</Label>
							<Input
								id="prefix"
								placeholder="ex: DOC_"
								value={prefix}
								onChange={(e) => setPrefix(e.target.value)}
							/>
						</div>

						{/* Number Controls */}
						<div className="grid grid-cols-2 gap-4">
							<div className="space-y-2">
								<Label htmlFor="start" className="text-sm font-medium">
									Início
								</Label>
								<Input
									id="start"
									type="number"
									min="1"
									placeholder="1"
									value={startNumber}
									onChange={(e) => setStartNumber(e.target.value)}
								/>
							</div>
							<div className="space-y-2">
								<Label htmlFor="current" className="text-sm font-medium">
									Atual
								</Label>
								<div className="flex gap-2">
									<Input
										id="current"
										type="number"
										min="1"
										placeholder="1"
										value={currentNumber}
										onChange={(e) => setCurrentNumber(e.target.value)}
										className="flex-1"
									/>
									<Button
										variant="outline"
										size="icon"
										onClick={handleReset}
										className="shrink-0"
										title="Resetar contador"
									>
										<RotateCcw className="h-4 w-4" />
									</Button>
								</div>
							</div>
						</div>

						{/* Start Button */}
						<Button
							onClick={handleStart}
							className="w-full mt-4"
							variant={isRunning ? "destructive" : "default"}
							size="lg"
						>
							{isRunning ? (
								<>
									<Square className="h-5 w-5 mr-2" />
									Parar Monitoramento
								</>
							) : (
								<>
									<Play className="h-5 w-5 mr-2" />
									Iniciar Monitoramento
								</>
							)}
						</Button>
					</CardContent>
				</Card>

				{/* File Updates Card */}
				<Card className="border border-[var(--border)] shadow-md">
					<CardHeader className="pb-3">
						<CardTitle className="text-lg flex items-center gap-2">
							<FileText className="h-5 w-5" />
							Atualizações de Arquivos
							{isRunning && (
								<span className="ml-auto flex items-center gap-1.5">
									<span className="h-2 w-2 rounded-full bg-green-500 animate-pulse" />
									<span className="text-xs font-normal text-[var(--muted-foreground)]">
										Ativo
									</span>
								</span>
							)}
						</CardTitle>
					</CardHeader>
					<CardContent>
						<div className="space-y-3 max-h-[200px] overflow-y-auto">
							{recentFiles.length > 0 ? (
								recentFiles.map((file) => (
									<div
										key={file.id}
										className="rounded-md bg-[var(--muted)]/50 p-3 space-y-1"
									>
										<p className="text-sm">
											<span className="text-[var(--muted-foreground)]">
												Adicionado:
											</span>{" "}
											<span className="font-medium text-[var(--foreground)]">
												{file.original_name}
											</span>
										</p>
										<p className="text-sm">
											<span className="text-[var(--muted-foreground)]">
												Renomeado:
											</span>{" "}
											<span className="font-mono text-xs text-[var(--primary)]">
												{file.new_name}
											</span>
										</p>
										<p className="text-xs text-[var(--muted-foreground)]">
											{file.renamed_at}
										</p>
									</div>
								))
							) : (
								<p className="text-sm text-[var(--muted-foreground)] text-center py-2">
									{isRunning
										? "Aguardando novos arquivos..."
										: "Inicie o monitoramento para ver as atualizações"}
								</p>
							)}
						</div>
					</CardContent>
				</Card>

				{/* Logs Card */}
				<Card className="border border-[var(--border)] shadow-md">
					<CardHeader className="pb-3">
						<CardTitle className="text-lg flex items-center gap-2">
							<FileText className="h-5 w-5" />
							Logs
							{isRunning && (
								<span className="ml-auto flex items-center gap-1.5">
									<span className="h-2 w-2 rounded-full bg-green-500 animate-pulse" />
									<span className="text-xs font-normal text-[var(--muted-foreground)]">
										Monitorando
									</span>
								</span>
							)}
						</CardTitle>
					</CardHeader>
					<CardContent>
						<Textarea
							readOnly
							value={logs}
							className="min-h-[200px] font-mono text-xs bg-[var(--muted)]/50 resize-none"
							placeholder="Os logs aparecerão aqui..."
						/>
					</CardContent>
				</Card>

				{/* Preview */}
				<Card className="border border-[var(--border)] shadow-md bg-[var(--muted)]/30">
					<CardContent className="py-4">
						<p className="text-xs text-[var(--muted-foreground)] text-center">
							Exemplo de renomeação:
						</p>
						<p className="text-sm font-mono text-center mt-1 text-[var(--foreground)]">
							video.mp4 → {prefix}
							{previewNumber}_video.mp4
						</p>
					</CardContent>
				</Card>
			</div>
		</div>
	);
}

export default App;
