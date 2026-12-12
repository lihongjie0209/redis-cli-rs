"""Guard the synthetic transfer model; no real migration-engine assertions."""
import binascii
import importlib.util
import pathlib
import socket
import threading
import unittest

TOOLS=pathlib.Path(__file__).resolve().parents[1]/'tools'
spec=importlib.util.spec_from_file_location('host_migrate',TOOLS/'cluster-host-migrate.py')
module=importlib.util.module_from_spec(spec);spec.loader.exec_module(module)


class HostMigrateModelTests(unittest.TestCase):
    def test_key_and_advertised_first_peer_are_preserved(self):
        support=module.load(TOOLS/'cluster-repair-order.py','migrate_support_unit')
        peers=module.make_peers(support)
        try:
            peers.start()
            self.assertEqual(binascii.crc_hqx(peers.key,0)%16384,2)
            nodes=peers.topology('A')
            self.assertIn(support.IDS['B']+b' h-\xff:',nodes)
            self.assertIn(b'[2->-'+support.IDS['B']+b'] [2->-'+support.IDS['C']+b']',nodes)
            self.assertEqual(peers.keys,{'A':[peers.key],'B':[],'C':[]})
        finally:
            peers.finish();peers.close()

    def test_lossy_host_is_rejected_without_modeled_transfer(self):
        support=module.load(TOOLS/'cluster-repair-order.py','migrate_support_reject')
        peers=module.make_peers(support);client,server=socket.socketpair()
        try:
            peers.start();peers.accepted['B']=1
            args=[b'MIGRATE',b'h-\xef\xbf\xbd',str(peers.ports['B']).encode(),b'',b'0',b'60000',b'KEYS',peers.key]
            command=b'*'+str(len(args)).encode()+b'\r\n'+b''.join(b'$'+str(len(v)).encode()+b'\r\n'+v+b'\r\n' for v in args)
            thread=threading.Thread(target=peers.serve,args=('A',server));thread.start();client.sendall(command);client.shutdown(socket.SHUT_WR);thread.join(2)
            self.assertFalse(thread.is_alive());self.assertEqual(client.recv(100),b'')
            self.assertEqual(peers.transfers,[]);self.assertEqual(peers.keys['A'],[peers.key]);self.assertTrue(any('undeclared fixture command' in e for e in peers.errors))
        finally:
            client.close();server.close();peers.finish();peers.close()


if __name__=='__main__':unittest.main()
