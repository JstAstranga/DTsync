import { useCallback, useMemo, useRef, useState } from 'react';
import type { Dispatch, MutableRefObject, SetStateAction } from 'react';
import type {
  DeviceInfo,
  DiscoveredLanDevice,
  MultiDeviceItem,
  QrPairingData,
  QrPairingStatus,
  SavedDevice,
  ToastMessage,
  UsbDebugStatus,
} from '../types/dtsync';
import { postIpcAction, safeGetStorage } from '../utils/storage';
import type { ActiveModalId, GuideBrand, WifiTabMode } from './dtsyncTypes';
import { resolveUsbDebugStatusFallback } from './deviceSyncHelpers';
import { isValidIpv4Client, isValidPortClient } from './hotkeyUtils';

interface UseWifiPairingParams {
  showToast: (msg: string, type?: ToastMessage['type'], durationMs?: number) => void;
  setActiveModalRef: MutableRefObject<Dispatch<SetStateAction<ActiveModalId>> | null>;
  multiDevices: MultiDeviceItem[];
  deviceInfo: DeviceInfo;
  savedDevicesRef: MutableRefObject<SavedDevice[]>;
}

export function useWifiPairing({
  showToast,
  setActiveModalRef,
  multiDevices,
  deviceInfo,
  savedDevicesRef,
}: UseWifiPairingParams) {
  const [lanScanResults, setLanScanResults] = useState<DiscoveredLanDevice[]>([]);
  const [isScanningLan, setIsScanningLan] = useState(false);
  const [wifiTabMode, setWifiTabMode] = useState<WifiTabMode>('qr');
  const [wifiDetectedIp, setWifiDetectedIp] = useState('');
  const [wifiPairIp, setWifiPairIp] = useState('');
  const [wifiPort, setWifiPort] = useState('5555');
  const [wifiPairCode, setWifiPairCode] = useState('');
  const [wifiPairPort, setWifiPairPort] = useState('');
  const [guideBrand, setGuideBrand] = useState<GuideBrand>('samsung');
  const [qrData, setQrData] = useState<QrPairingData | null>(null);
  const [qrStatus, setQrStatus] = useState<QrPairingStatus>('waiting');
  const [usbDebugStatus, setUsbDebugStatus] = useState<UsbDebugStatus | null>(null);
  const [isTestingUsb, setIsTestingUsb] = useState(false);

  const wifiDetectedIpRef = useRef(wifiDetectedIp);
  wifiDetectedIpRef.current = wifiDetectedIp;
  const wifiPairIpRef = useRef(wifiPairIp);
  wifiPairIpRef.current = wifiPairIp;
  const wifiPortRef = useRef(wifiPort);
  wifiPortRef.current = wifiPort;
  const wifiPairCodeRef = useRef(wifiPairCode);
  wifiPairCodeRef.current = wifiPairCode;
  const wifiPairPortRef = useRef(wifiPairPort);
  wifiPairPortRef.current = wifiPairPort;

  const checkUsbDebugging = useCallback(() => {
    setIsTestingUsb(true);
    postIpcAction('check_usb_debugging');
  }, []);

  const openWifiConnectModal = useCallback(
    (initialTab?: WifiTabMode | unknown) => {
      const targetTab: WifiTabMode =
        initialTab === 'auto' || initialTab === 'manual' || initialTab === 'qr' ? initialTab : 'qr';
      setWifiTabMode(targetTab);
      setActiveModalRef.current?.('wifi');
      setIsTestingUsb(true);
      if (targetTab === 'qr') {
        setQrStatus('waiting');
        postIpcAction('start_qr_pairing');
      }
      postIpcAction('open_wifi_modal');
      postIpcAction('get_saved_devices');
    },
    [setActiveModalRef],
  );

  const detectWifiIp = useCallback(() => postIpcAction('detect_wifi_ip'), []);
  const startLanDeviceScan = useCallback(() => {
    setIsScanningLan(true);
    postIpcAction('scan_lan_devices');
  }, []);

  const connectWifiDirect = useCallback(
    (ip: string, port = 5555) => {
      const cleanIp = ip.trim();
      const parsedPort = Number.isFinite(port) ? Math.trunc(port) : 5555;
      if (!isValidIpv4Client(cleanIp) || !isValidPortClient(parsedPort)) {
        const curLang = safeGetStorage('dtsync_lang') || 'fr';
        const msg =
          curLang === 'en'
            ? 'Enter a valid IPv4 address and port (e.g. 192.168.1.45:5555).'
            : curLang === 'es'
              ? 'Introduce una IPv4 y un puerto válidos (ej. 192.168.1.45:5555).'
              : 'Saisissez une adresse IPv4 et un port valides (ex. 192.168.1.45:5555).';
        showToast(msg, 'warn', 5000);
        return;
      }
      postIpcAction('connect_wifi_direct', {
        ip: cleanIp,
        port: parsedPort,
        endpoint: `${cleanIp}:${parsedPort}`,
      });
    },
    [showToast],
  );

  const pairWirelessDebugging = useCallback(
    (ip: string, pairPort: number, code: string, connectPort = 5555) => {
      const cleanIp = ip.trim();
      const cleanCode = code.trim();
      const cleanPairPort = Number.isFinite(pairPort) ? Math.trunc(pairPort) : 0;
      const cleanConnPort = Number.isFinite(connectPort) ? Math.trunc(connectPort) : 5555;
      if (
        !isValidIpv4Client(cleanIp) ||
        !isValidPortClient(cleanPairPort) ||
        !/^\d{6}$/.test(cleanCode) ||
        !isValidPortClient(cleanConnPort)
      ) {
        const curLang = safeGetStorage('dtsync_lang') || 'fr';
        const msg =
          curLang === 'en'
            ? 'Check the IPv4 address, pairing port, and 6-digit pairing code.'
            : curLang === 'es'
              ? 'Verifica la IPv4, el puerto de emparejamiento y el código de 6 dígitos.'
              : "Vérifiez l'adresse IP, le port d'appairage et le code à 6 chiffres.";
        showToast(msg, 'warn', 5000);
        return;
      }
      postIpcAction('pair_wireless_debugging', {
        ip: cleanIp,
        pair_port: cleanPairPort,
        port: cleanConnPort,
        code: cleanCode,
      });
    },
    [showToast],
  );

  const regenerateQrCode = useCallback(() => {
    setQrStatus('waiting');
    postIpcAction('start_qr_pairing');
  }, []);

  const connectSavedDevice = useCallback((dev: SavedDevice) => {
    postIpcAction('connect_saved_device', { id: dev.id, ip: dev.ip, port: dev.port || 5555 });
  }, []);

  const deleteSavedDevice = useCallback(
    (id: string) => postIpcAction('delete_saved_device', { id }),
    [],
  );

  const toggleDeviceAutoConnect = useCallback((id: string, enabled: boolean) => {
    postIpcAction('set_device_auto_connect', { id, enabled });
  }, []);

  const toggleAutoConnectAll = useCallback(
    (enabled: boolean) => {
      savedDevicesRef.current.forEach((dev) => {
        postIpcAction('set_device_auto_connect', { id: dev.id, enabled });
      });
    },
    [savedDevicesRef],
  );

  const resolvedUsbDebugStatus = useMemo(
    () => resolveUsbDebugStatusFallback(usbDebugStatus, multiDevices, deviceInfo),
    [usbDebugStatus, multiDevices, deviceInfo],
  );

  const publicApi = useMemo(
    () => ({
      lanScanResults,
      isScanningLan,
      wifiTabMode,
      setWifiTabMode,
      wifiDetectedIp,
      guideBrand,
      setGuideBrand,
      qrData,
      qrStatus,
      openWifiConnectModal,
      usbDebugStatus: resolvedUsbDebugStatus,
      isTestingUsb,
      checkUsbDebugging,
      detectWifiIp,
      startLanDeviceScan,
      connectWifiDirect,
      pairWirelessDebugging,
      regenerateQrCode,
      connectSavedDevice,
      deleteSavedDevice,
      toggleDeviceAutoConnect,
      toggleAutoConnectAll,
    }),
    [
      lanScanResults,
      isScanningLan,
      wifiTabMode,
      wifiDetectedIp,
      guideBrand,
      qrData,
      qrStatus,
      openWifiConnectModal,
      resolvedUsbDebugStatus,
      isTestingUsb,
      checkUsbDebugging,
      detectWifiIp,
      startLanDeviceScan,
      connectWifiDirect,
      pairWirelessDebugging,
      regenerateQrCode,
      connectSavedDevice,
      deleteSavedDevice,
      toggleDeviceAutoConnect,
      toggleAutoConnectAll,
    ],
  );

  return {
    wifiPairIp,
    setWifiPairIp,
    wifiPort,
    setWifiPort,
    wifiPairCode,
    setWifiPairCode,
    wifiPairPort,
    setWifiPairPort,
    setWifiDetectedIp,
    setLanScanResults,
    setIsScanningLan,
    setGuideBrand,
    setQrData,
    setQrStatus,
    setUsbDebugStatus,
    setIsTestingUsb,
    wifiDetectedIpRef,
    wifiPairIpRef,
    wifiPortRef,
    wifiPairCodeRef,
    wifiPairPortRef,
    openWifiConnectModal,
    connectSavedDevice,
    deleteSavedDevice,
    regenerateQrCode,
    pairWirelessDebugging,
    connectWifiDirect,
    publicApi,
  };
}
