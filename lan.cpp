// Enumerate only local interface addresses; no packets or remote calls.
#define WIN32_LEAN_AND_MEAN
#include <winsock2.h>
#include <windows.h>
#include <iphlpapi.h>
#include <vector>
#include <cwchar>
extern "C" int local_lan_address(wchar_t* out,int cap){
 if(!out||cap<24)return 0;out[0]=0;
 ULONG len=15000;std::vector<unsigned char> bytes(len);
 const ULONG flags=GAA_FLAG_SKIP_ANYCAST|GAA_FLAG_SKIP_MULTICAST|GAA_FLAG_SKIP_DNS_SERVER|GAA_FLAG_INCLUDE_GATEWAYS;
 ULONG rc=GetAdaptersAddresses(AF_INET,flags,nullptr,(IP_ADAPTER_ADDRESSES*)bytes.data(),&len);
 if(rc==ERROR_BUFFER_OVERFLOW){if(len>2*1024*1024)return 0;bytes.resize(len);rc=GetAdaptersAddresses(AF_INET,flags,nullptr,(IP_ADAPTER_ADDRESSES*)bytes.data(),&len);}
 if(rc!=NO_ERROR)return 0;
 int best=-1;unsigned char addr[4]={};
 for(auto a=(IP_ADAPTER_ADDRESSES*)bytes.data();a;a=a->Next){
  if(a->OperStatus!=IfOperStatusUp||a->IfType==IF_TYPE_SOFTWARE_LOOPBACK||a->IfType==IF_TYPE_TUNNEL)continue;
  for(auto u=a->FirstUnicastAddress;u;u=u->Next){
   if(!u->Address.lpSockaddr||u->Address.lpSockaddr->sa_family!=AF_INET)continue;
   auto s=(SOCKADDR_IN*)u->Address.lpSockaddr;auto p=(unsigned char*)&s->sin_addr.S_un.S_addr;
   if(!(p[0]==10||(p[0]==172&&p[1]>=16&&p[1]<=31)||(p[0]==192&&p[1]==168)))continue;
   int score=(a->IfType==IF_TYPE_IEEE80211)?50:(a->IfType==IF_TYPE_ETHERNET_CSMACD)?40:15;
   if(a->FirstGatewayAddress)score+=15;
   if(score>best){best=score;for(int i=0;i<4;i++)addr[i]=p[i];}
  }
 }
 if(best<0)return 0;
 int n=swprintf_s(out,cap,L"%u.%u.%u.%u:39652",addr[0],addr[1],addr[2],addr[3]);return n>0?n:0;
}
