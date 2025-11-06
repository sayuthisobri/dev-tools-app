use crate::errors::{APIError, ApiResult};
use crate::utils::wsdl::{Wsdl, SoapVersion, NamespaceResolver};
use std::collections::HashMap;
use tauri::command;

pub mod commands {
    use super::*;

    #[command(async)]
    pub async fn load_wsdl(path: String) -> ApiResult<Wsdl> {
        log::info!("Loading WSDL from path: {}", path);
        match Wsdl::load_async(&path).await {
            Ok(wsdl) => Ok((*wsdl).clone()),
            Err(e) => {
                log::error!("Failed to load WSDL: {}", e);
                Err(APIError::General(format!("Failed to load WSDL: {}", e)))
            }
        }
    }

    #[command]
    pub fn wsdl_list_services(wsdl: Wsdl) -> ApiResult<HashMap<String, Vec<String>>> {
        log::info!("Listing services for WSDL: {}", wsdl.name);
        let mut services = HashMap::new();
        for (service_name, ports) in &wsdl.services {
            let operations: Vec<String> = ports
                .iter()
                .flat_map(|port| port.binding.operations.iter().map(|op| op.name.clone()))
                .collect();
            services.insert(service_name.clone(), operations);
        }
        Ok(services)
    }

    #[command]
    pub fn wsdl_list_operations(wsdl: Wsdl, service_name: String) -> ApiResult<Vec<String>> {
        log::info!("Listing operations for service: {} in WSDL: {}", service_name, wsdl.name);
        if let Some(ports) = wsdl.services.get(&service_name) {
            let operations: Vec<String> = ports
                .iter()
                .flat_map(|port| port.binding.operations.iter().map(|op| op.name.clone()))
                .collect();
            Ok(operations)
        } else {
            Err(APIError::General(format!("Service '{}' not found", service_name)))
        }
    }

    #[command]
    pub fn wsdl_generate_soap_request(
        wsdl: Wsdl,
        service_name: String,
        operation_name: String,
        values: HashMap<String, String>,
        soap_version: String,
    ) -> ApiResult<String> {
        log::info!("Generating SOAP request for operation: {} in service: {}", operation_name, service_name);

        let soap_ver = match soap_version.as_str() {
            "1.1" => SoapVersion::Soap11,
            "1.2" => SoapVersion::Soap12,
            _ => return Err(APIError::General("Invalid SOAP version. Use '1.1' or '1.2'".to_string())),
        };

        if let Some(ports) = wsdl.services.get(&service_name) {
            for port in ports {
                if let Some(operation) = port.binding.operations.iter().find(|op| op.name == operation_name) {
                    let resolver = NamespaceResolver::new(); // You might need to build this from wsdl.ns
                    return match operation.generate_soap_envelope(&values, soap_ver, &wsdl.target_ns, &wsdl.ns, Some(&resolver)) {
                        Ok(envelope) => Ok(envelope),
                        Err(e) => Err(APIError::General(format!("Failed to generate SOAP envelope: {}", e))),
                    };
                }
            }
            Err(APIError::General(format!("Operation '{}' not found in service '{}'", operation_name, service_name)))
        } else {
            Err(APIError::General(format!("Service '{}' not found", service_name)))
        }
    }

    #[command(async)]
    pub async fn clear_wsdl_cache() -> ApiResult<()> {
        log::info!("Clearing WSDL cache");
        Wsdl::clear_expired_cache(std::time::Duration::from_secs(0)).await;
        Ok(())
    }

    #[command]
    pub fn invalidate_wsdl_cache(path: String) -> ApiResult<()> {
        log::info!("Invalidating WSDL cache for path: {}", path);
        Wsdl::invalidate_cache(&path);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

use std::fs;
use tempfile::TempDir;

    // Mock WSDL content for testing
    const MOCK_WSDL_BASIC: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<definitions xmlns="http://schemas.xmlsoap.org/wsdl/"
             xmlns:soap="http://schemas.xmlsoap.org/wsdl/soap/"
             xmlns:tns="http://example.com/test"
             xmlns:xsd="http://www.w3.org/2001/XMLSchema"
             targetNamespace="http://example.com/test"
             name="TestService">

    <types>
        <xsd:schema targetNamespace="http://example.com/test">
            <xsd:element name="TestOperation">
                <xsd:complexType>
                    <xsd:sequence>
                        <xsd:element name="param1" type="xsd:string"/>
                    </xsd:sequence>
                </xsd:complexType>
            </xsd:element>
            <xsd:element name="TestOperationResponse">
                <xsd:complexType>
                    <xsd:sequence>
                        <xsd:element name="result" type="xsd:string"/>
                    </xsd:sequence>
                </xsd:complexType>
            </xsd:element>
        </xsd:schema>
    </types>

    <message name="TestOperationRequest">
        <part name="parameters" element="tns:TestOperation"/>
    </message>
    <message name="TestOperationResponse">
        <part name="parameters" element="tns:TestOperationResponse"/>
    </message>

    <portType name="TestPortType">
        <operation name="TestOperation">
            <input message="tns:TestOperationRequest"/>
            <output message="tns:TestOperationResponse"/>
        </operation>
    </portType>

    <binding name="TestBinding" type="tns:TestPortType">
        <soap:binding transport="http://schemas.xmlsoap.org/soap/http"/>
        <operation name="TestOperation">
            <soap:operation soapAction="TestOperation"/>
            <input><soap:body use="literal"/></input>
            <output><soap:body use="literal"/></output>
        </operation>
    </binding>

    <service name="TestService">
        <port name="TestPort" binding="tns:TestBinding">
            <soap:address location="http://example.com/test"/>
        </port>
    </service>
</definitions>"#;

    const MOCK_WSDL_MULTIPLE_OPERATIONS: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<definitions xmlns="http://schemas.xmlsoap.org/wsdl/"
             xmlns:soap="http://schemas.xmlsoap.org/wsdl/soap/"
             xmlns:tns="http://example.com/test"
             xmlns:xsd="http://www.w3.org/2001/XMLSchema"
             targetNamespace="http://example.com/test"
             name="MultiOpService">

    <types>
        <xsd:schema targetNamespace="http://example.com/test">
            <xsd:element name="Op1Request">
                <xsd:complexType>
                    <xsd:sequence>
                        <xsd:element name="input1" type="xsd:string"/>
                    </xsd:sequence>
                </xsd:complexType>
            </xsd:element>
            <xsd:element name="Op1Response">
                <xsd:complexType>
                    <xsd:sequence>
                        <xsd:element name="output1" type="xsd:string"/>
                    </xsd:sequence>
                </xsd:complexType>
            </xsd:element>
            <xsd:element name="Op2Request">
                <xsd:complexType>
                    <xsd:sequence>
                        <xsd:element name="input2" type="xsd:int"/>
                    </xsd:sequence>
                </xsd:complexType>
            </xsd:element>
            <xsd:element name="Op2Response">
                <xsd:complexType>
                    <xsd:sequence>
                        <xsd:element name="output2" type="xsd:int"/>
                    </xsd:sequence>
                </xsd:complexType>
            </xsd:element>
        </xsd:schema>
    </types>

    <message name="Op1RequestMsg">
        <part name="parameters" element="tns:Op1Request"/>
    </message>
    <message name="Op1ResponseMsg">
        <part name="parameters" element="tns:Op1Response"/>
    </message>
    <message name="Op2RequestMsg">
        <part name="parameters" element="tns:Op2Request"/>
    </message>
    <message name="Op2ResponseMsg">
        <part name="parameters" element="tns:Op2Response"/>
    </message>

    <portType name="MultiOpPortType">
        <operation name="Operation1">
            <input message="tns:Op1RequestMsg"/>
            <output message="tns:Op1ResponseMsg"/>
        </operation>
        <operation name="Operation2">
            <input message="tns:Op2RequestMsg"/>
            <output message="tns:Op2ResponseMsg"/>
        </operation>
    </portType>

    <binding name="MultiOpBinding" type="tns:MultiOpPortType">
        <soap:binding transport="http://schemas.xmlsoap.org/soap/http"/>
        <operation name="Operation1">
            <soap:operation soapAction="Operation1"/>
            <input><soap:body use="literal"/></input>
            <output><soap:body use="literal"/></output>
        </operation>
        <operation name="Operation2">
            <soap:operation soapAction="Operation2"/>
            <input><soap:body use="literal"/></input>
            <output><soap:body use="literal"/></output>
        </operation>
    </binding>

    <service name="MultiOpService">
        <port name="MultiOpPort" binding="tns:MultiOpBinding">
            <soap:address location="http://example.com/multi"/>
        </port>
    </service>
</definitions>"#;

    fn create_temp_wsdl(content: &str, filename: &str) -> (String, TempDir) {
        let temp_dir = TempDir::new().unwrap();
        let file_path = temp_dir.path().join(filename);
        fs::write(&file_path, content).unwrap();
        (file_path.to_string_lossy().to_string(), temp_dir)
    }

    #[tokio::test]
    async fn test_load_wsdl_success() {
        let (wsdl_path, _temp_dir) = create_temp_wsdl(MOCK_WSDL_BASIC, "test.wsdl");
        let result = commands::load_wsdl(wsdl_path).await;

        assert!(result.is_ok());
        let wsdl = result.unwrap();
        assert_eq!(wsdl.name, "TestService");
        assert!(wsdl.services.contains_key("TestService"));
    }

    #[tokio::test]
    async fn test_load_wsdl_invalid_path() {
        let result = commands::load_wsdl("nonexistent.wsdl".to_string()).await;
        assert!(result.is_err());
        assert!(matches!(result.unwrap_err(), APIError::General(_)));
    }

    #[tokio::test]
    async fn test_list_services() {
        let (wsdl_path, _temp_dir) = create_temp_wsdl(MOCK_WSDL_BASIC, "test.wsdl");
        let wsdl = commands::load_wsdl(wsdl_path).await.unwrap();
        let result = commands::wsdl_list_services(wsdl);

        assert!(result.is_ok());
        let services = result.unwrap();
        assert!(services.contains_key("TestService"));
        assert_eq!(services["TestService"], vec!["TestOperation"]);
    }

    #[tokio::test]
    async fn test_list_operations() {
        let (wsdl_path, _temp_dir) = create_temp_wsdl(MOCK_WSDL_BASIC, "test.wsdl");
        let wsdl = commands::load_wsdl(wsdl_path).await.unwrap();
        let result = commands::wsdl_list_operations(wsdl, "TestService".to_string());

        assert!(result.is_ok());
        let operations = result.unwrap();
        assert_eq!(operations, vec!["TestOperation"]);
    }

    #[tokio::test]
    async fn test_list_operations_nonexistent_service() {
        let (wsdl_path, _temp_dir) = create_temp_wsdl(MOCK_WSDL_BASIC, "test.wsdl");
        let wsdl = commands::load_wsdl(wsdl_path).await.unwrap();
        let result = commands::wsdl_list_operations(wsdl, "NonExistentService".to_string());

        assert!(result.is_err());
        assert!(matches!(result.unwrap_err(), APIError::General(_)));
    }

    #[tokio::test]
    async fn test_generate_soap_request_soap11() {
        let (wsdl_path, _temp_dir) = create_temp_wsdl(MOCK_WSDL_BASIC, "test.wsdl");
        let wsdl = commands::load_wsdl(wsdl_path).await.unwrap();

        let values = [("param1".to_string(), "test_value".to_string())].into_iter().collect();
        let result = commands::wsdl_generate_soap_request(
            wsdl,
            "TestService".to_string(),
            "TestOperation".to_string(),
            values,
            "1.1".to_string(),
        );

        assert!(result.is_ok());
        let envelope = result.unwrap();
        assert!(envelope.contains("<?xml version=\"1.0\" encoding=\"UTF-8\"?>"));
        assert!(envelope.contains("<soap:Envelope"));
        assert!(envelope.contains("xmlns:soap=\"http://schemas.xmlsoap.org/soap/envelope/\""));
        assert!(envelope.contains("<tns:TestOperation>"));
        assert!(envelope.contains("test_value"));
        assert!(envelope.contains("</tns:TestOperation>"));
    }

    #[tokio::test]
    async fn test_generate_soap_request_soap12() {
        let (wsdl_path, _temp_dir) = create_temp_wsdl(MOCK_WSDL_BASIC, "test.wsdl");
        let wsdl = commands::load_wsdl(wsdl_path).await.unwrap();

        let values = [("param1".to_string(), "test_value".to_string())].into_iter().collect();
        let result = commands::wsdl_generate_soap_request(
            wsdl,
            "TestService".to_string(),
            "TestOperation".to_string(),
            values,
            "1.2".to_string(),
        );

        assert!(result.is_ok());
        let envelope = result.unwrap();
        assert!(envelope.contains("xmlns:soap=\"http://www.w3.org/2003/05/soap-envelope\""));
    }

    #[tokio::test]
    async fn test_generate_soap_request_invalid_soap_version() {
        let (wsdl_path, _temp_dir) = create_temp_wsdl(MOCK_WSDL_BASIC, "test.wsdl");
        let wsdl = commands::load_wsdl(wsdl_path).await.unwrap();

        let values = HashMap::new();
        let result = commands::wsdl_generate_soap_request(
            wsdl,
            "TestService".to_string(),
            "TestOperation".to_string(),
            values,
            "1.3".to_string(),
        );

        assert!(result.is_err());
        assert!(matches!(result.unwrap_err(), APIError::General(_)));
    }

    #[tokio::test]
    async fn test_generate_soap_request_nonexistent_service() {
        let (wsdl_path, _temp_dir) = create_temp_wsdl(MOCK_WSDL_BASIC, "test.wsdl");
        let wsdl = commands::load_wsdl(wsdl_path).await.unwrap();

        let values = HashMap::new();
        let result = commands::wsdl_generate_soap_request(
            wsdl,
            "NonExistentService".to_string(),
            "TestOperation".to_string(),
            values,
            "1.1".to_string(),
        );

        assert!(result.is_err());
        assert!(matches!(result.unwrap_err(), APIError::General(_)));
    }

    #[tokio::test]
    async fn test_generate_soap_request_nonexistent_operation() {
        let (wsdl_path, _temp_dir) = create_temp_wsdl(MOCK_WSDL_BASIC, "test.wsdl");
        let wsdl = commands::load_wsdl(wsdl_path).await.unwrap();

        let values = HashMap::new();
        let result = commands::wsdl_generate_soap_request(
            wsdl,
            "TestService".to_string(),
            "NonExistentOperation".to_string(),
            values,
            "1.1".to_string(),
        );

        assert!(result.is_err());
        assert!(matches!(result.unwrap_err(), APIError::General(_)));
    }

    #[tokio::test]
    async fn test_list_services_multiple_operations() {
        let (wsdl_path, _temp_dir) = create_temp_wsdl(MOCK_WSDL_MULTIPLE_OPERATIONS, "multi.wsdl");
        let wsdl = commands::load_wsdl(wsdl_path).await.unwrap();
        let result = commands::wsdl_list_services(wsdl);

        assert!(result.is_ok());
        let services = result.unwrap();
        assert!(services.contains_key("MultiOpService"));
        let operations = &services["MultiOpService"];
        assert!(operations.contains(&"Operation1".to_string()));
        assert!(operations.contains(&"Operation2".to_string()));
    }

    #[tokio::test]
    async fn test_clear_wsdl_cache() {
        let result = commands::clear_wsdl_cache().await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn test_invalidate_wsdl_cache() {
        let result = commands::invalidate_wsdl_cache("test.wsdl".to_string());
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn test_end_to_end_soap_generation() {
        // Create a temporary WSDL file
        let (wsdl_path, _temp_dir) = create_temp_wsdl(MOCK_WSDL_BASIC, "e2e.wsdl");

        // Load WSDL
        let wsdl = commands::load_wsdl(wsdl_path).await.unwrap();

        // List services
        let services = commands::wsdl_list_services(wsdl.clone()).unwrap();
        assert!(services.contains_key("TestService"));

        // List operations
        let operations = commands::wsdl_list_operations(wsdl.clone(), "TestService".to_string()).unwrap();
        assert_eq!(operations, vec!["TestOperation"]);

        // Generate SOAP request
        let values = [("param1".to_string(), "integration_test_value".to_string())].into_iter().collect();
        let envelope = commands::wsdl_generate_soap_request(
            wsdl,
            "TestService".to_string(),
            "TestOperation".to_string(),
            values,
            "1.1".to_string(),
        ).unwrap();

        // Verify the envelope contains expected elements
        assert!(envelope.contains("<tns:TestOperation>"));
        assert!(envelope.contains("<tns:param1>integration_test_value</tns:param1>"));
        assert!(envelope.contains("</tns:TestOperation>"));
        assert!(envelope.contains("<soap:Body>"));
        assert!(envelope.contains("</soap:Envelope>"));
    }
}