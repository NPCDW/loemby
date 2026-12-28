import { defineStore } from 'pinia';
import { ref } from 'vue';

interface ServerPlaybackState {
    itemId: string;
    pending: boolean;
}

export const usePlaybackStatus = defineStore('playbackStatus', () => {
    const playingByServer = ref<Record<string, ServerPlaybackState>>({});

    function isPlaying(embyServerId: string): boolean {
        return playingByServer.value[embyServerId] !== undefined;
    }

    function beginPlayback(embyServerId: string, itemId: string) {
        if (!isPlaying(embyServerId)) {
            playingByServer.value[embyServerId] = { itemId, pending: true };
        }
    }

    function playbackStarted(embyServerId: string, itemId: string) {
        playingByServer.value[embyServerId] = { itemId, pending: false };
    }

    function playbackStopped(embyServerId: string, itemId: string) {
        const playback = playingByServer.value[embyServerId];
        if (playback?.itemId === itemId) {
            delete playingByServer.value[embyServerId];
        }
    }

    function playbackRequestFailed(embyServerId: string, itemId: string) {
        const playback = playingByServer.value[embyServerId];
        if (playback?.itemId === itemId && playback.pending) {
            delete playingByServer.value[embyServerId];
        }
    }

    return { isPlaying, beginPlayback, playbackStarted, playbackStopped, playbackRequestFailed };
});
