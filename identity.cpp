// Ephemeral TLS certificate using the operating system cryptographic provider.
// It never modifies the machine trust store, creates a persistent key, or needs pwsh.
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <ncrypt.h>
#include <wincrypt.h>
#include <vector>
#include <cstring>
struct Provider {NCRYPT_PROV_HANDLE h=0;~Provider(){if(h)NCryptFreeObject(h);}};
struct Key {NCRYPT_KEY_HANDLE h=0;~Key(){if(h)NCryptFreeObject(h);}};
struct Cert {PCCERT_CONTEXT c=nullptr;~Cert(){if(c)CertFreeCertificateContext(c);}};
struct Allocation {void* p=nullptr;~Allocation(){if(p)LocalFree(p);}};
static HRESULT status(SECURITY_STATUS s){return (HRESULT)s;}
static HRESULT error(){return HRESULT_FROM_WIN32(GetLastError());}
#define TRY(x) {SECURITY_STATUS rc=(x);if(rc!=ERROR_SUCCESS)return status(rc);}
extern "C" long temporary_identity(unsigned char* certOut,unsigned long certCapacity,unsigned long* certLen,
                            unsigned char* keyOut,unsigned long keyCapacity,unsigned long* keyLen){
 if(!certOut||!keyOut||!certLen||!keyLen)return E_POINTER;*certLen=0;*keyLen=0;
 Provider prov; Key key;
 TRY(NCryptOpenStorageProvider(&prov.h,MS_KEY_STORAGE_PROVIDER,0));
 TRY(NCryptCreatePersistedKey(prov.h,&key.h,NCRYPT_RSA_ALGORITHM,nullptr,0,0));
 DWORD bits=2048;TRY(NCryptSetProperty(key.h,NCRYPT_LENGTH_PROPERTY,(PBYTE)&bits,sizeof(bits),0));
 DWORD policy=NCRYPT_ALLOW_PLAINTEXT_EXPORT_FLAG|NCRYPT_ALLOW_EXPORT_FLAG;
 TRY(NCryptSetProperty(key.h,NCRYPT_EXPORT_POLICY_PROPERTY,(PBYTE)&policy,sizeof(policy),0));
 TRY(NCryptFinalizeKey(key.h,0));
 const wchar_t* subject=L"CN=room.rave-rust.invalid";
 DWORD subjectLen=0;if(!CertStrToNameW(X509_ASN_ENCODING,subject,CERT_X500_NAME_STR,nullptr,nullptr,&subjectLen,nullptr))return error();
 std::vector<BYTE> name(subjectLen);if(!CertStrToNameW(X509_ASN_ENCODING,subject,CERT_X500_NAME_STR,nullptr,name.data(),&subjectLen,nullptr))return error();
 CERT_NAME_BLOB blob{subjectLen,name.data()};
 CERT_ALT_NAME_ENTRY entry{};entry.dwAltNameChoice=CERT_ALT_NAME_DNS_NAME;entry.pwszDNSName=(LPWSTR)L"room.rave-rust.invalid";
 CERT_ALT_NAME_INFO info{1,&entry};Allocation san;DWORD sanLen=0;
 if(!CryptEncodeObjectEx(X509_ASN_ENCODING,X509_ALTERNATE_NAME,&info,CRYPT_ENCODE_ALLOC_FLAG,nullptr,&san.p,&sanLen))return error();
 CERT_ENHKEY_USAGE usage{};LPSTR oid=(LPSTR)szOID_PKIX_KP_SERVER_AUTH;usage.cUsageIdentifier=1;usage.rgpszUsageIdentifier=&oid;
 Allocation eku;DWORD ekuLen=0;if(!CryptEncodeObjectEx(X509_ASN_ENCODING,X509_ENHANCED_KEY_USAGE,&usage,CRYPT_ENCODE_ALLOC_FLAG,nullptr,&eku.p,&ekuLen))return error();
 CERT_EXTENSION ext[2]{};ext[0].pszObjId=(LPSTR)szOID_SUBJECT_ALT_NAME2;ext[0].Value={sanLen,(BYTE*)san.p};
 ext[1].pszObjId=(LPSTR)szOID_ENHANCED_KEY_USAGE;ext[1].Value={ekuLen,(BYTE*)eku.p};
 CERT_EXTENSIONS extensions{2,ext};
 CRYPT_ALGORITHM_IDENTIFIER alg{};alg.pszObjId=(LPSTR)szOID_RSA_SHA256RSA;
 CRYPT_KEY_PROV_INFO pi{};pi.pwszProvName=(LPWSTR)MS_KEY_STORAGE_PROVIDER;pi.dwKeySpec=CERT_NCRYPT_KEY_SPEC;
 FILETIME now{};GetSystemTimeAsFileTime(&now);ULARGE_INTEGER ticks{};ticks.LowPart=now.dwLowDateTime;ticks.HighPart=now.dwHighDateTime;
 const ULONGLONG day=864000000000ULL;ULARGE_INTEGER before{},after{};before.QuadPart=ticks.QuadPart-day;after.QuadPart=ticks.QuadPart+365*day;
 FILETIME lo{before.LowPart,before.HighPart},hi{after.LowPart,after.HighPart};SYSTEMTIME start{},end{};
 if(!FileTimeToSystemTime(&lo,&start)||!FileTimeToSystemTime(&hi,&end))return error();
 Cert cert;cert.c=CertCreateSelfSignCertificate((HCRYPTPROV_OR_NCRYPT_KEY_HANDLE)key.h,&blob,CERT_CREATE_SELFSIGN_NO_KEY_INFO,&pi,&alg,&start,&end,&extensions);
 if(!cert.c)return error();
 if(cert.c->cbCertEncoded>certCapacity)return HRESULT_FROM_WIN32(ERROR_INSUFFICIENT_BUFFER);
 DWORD n=0;TRY(NCryptExportKey(key.h,0,NCRYPT_PKCS8_PRIVATE_KEY_BLOB,nullptr,nullptr,0,&n,0));
 if(n>keyCapacity)return HRESULT_FROM_WIN32(ERROR_INSUFFICIENT_BUFFER);
 TRY(NCryptExportKey(key.h,0,NCRYPT_PKCS8_PRIVATE_KEY_BLOB,nullptr,keyOut,keyCapacity,&n,0));
 memcpy(certOut,cert.c->pbCertEncoded,cert.c->cbCertEncoded);*certLen=cert.c->cbCertEncoded;*keyLen=n;return S_OK;
}
