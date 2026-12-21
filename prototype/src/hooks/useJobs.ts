import { useAppStore } from '../store/useAppStore';
import type { Job } from '../types';

export function useJobs(projectId?: string) {
  const jobs = useAppStore((s) => s.jobs);
  const cancelJob = useAppStore((s) => s.cancelJob);
  const retryJob = useAppStore((s) => s.retryJob);
  const startJob = useAppStore((s) => s.startJob);
  const runPipeline = useAppStore((s) => s.runPipeline);
  const deleteJob = useAppStore((s) => s.deleteJob);
  const clearFinished = (): void => {
    const state = useAppStore.getState();
    for (const job of state.jobs.filter((j) => j.status === 'done' || j.status === 'canceled')) state.deleteJob(job.id);
  };
  const list: Job[] = projectId ? jobs.filter((j) => j.projectId === projectId) : jobs;
  const active = list.filter((j) => j.status === 'running' || j.status === 'queued');
  return { jobs: list, active, cancelJob, retryJob, startJob, runPipeline, clearFinished, deleteJob };
}
