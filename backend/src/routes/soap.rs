use axum::body::Bytes;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use chrono::Utc;
use quick_xml::events::Event;
use quick_xml::reader::Reader;

pub async fn get_wsdl() -> Response {
    let wsdl = r#"<?xml version="1.0" encoding="UTF-8"?>
<definitions name="TestPodOrderService"
  targetNamespace="http://testpod.local/soap"
  xmlns:tns="http://testpod.local/soap"
  xmlns:soap="http://schemas.xmlsoap.org/wsdl/soap/"
  xmlns:xsd="http://www.w3.org/2001/XMLSchema"
  xmlns="http://schemas.xmlsoap.org/wsdl/">
  <types>
    <xsd:schema targetNamespace="http://testpod.local/soap">
      <xsd:element name="GetOrderStatusRequest">
        <xsd:complexType>
          <xsd:sequence>
            <xsd:element name="orderId" type="xsd:string"/>
          </xsd:sequence>
        </xsd:complexType>
      </xsd:element>
      <xsd:element name="CalculateTotalRequest">
        <xsd:complexType>
          <xsd:sequence>
            <xsd:element name="price" type="xsd:double"/>
            <xsd:element name="quantity" type="xsd:int"/>
          </xsd:sequence>
        </xsd:complexType>
      </xsd:element>
    </xsd:schema>
  </types>
  <message name="GetOrderStatusInput"><part name="parameters" element="tns:GetOrderStatusRequest"/></message>
  <message name="GetOrderStatusOutput"><part name="parameters" element="tns:GetOrderStatusResponse"/></message>
  <message name="CalculateTotalInput"><part name="parameters" element="tns:CalculateTotalRequest"/></message>
  <message name="CalculateTotalOutput"><part name="parameters" element="tns:CalculateTotalResponse"/></message>
  <portType name="OrderPortType">
    <operation name="GetOrderStatus">
      <input message="tns:GetOrderStatusInput"/>
      <output message="tns:GetOrderStatusOutput"/>
    </operation>
    <operation name="CalculateTotal">
      <input message="tns:CalculateTotalInput"/>
      <output message="tns:CalculateTotalOutput"/>
    </operation>
  </portType>
  <binding name="OrderBinding" type="tns:OrderPortType">
    <soap:binding style="document" transport="http://schemas.xmlsoap.org/soap/http"/>
    <operation name="GetOrderStatus">
      <soap:operation soapAction="http://testpod.local/soap/GetOrderStatus"/>
      <input><soap:body use="literal"/></input>
      <output><soap:body use="literal"/></output>
    </operation>
    <operation name="CalculateTotal">
      <soap:operation soapAction="http://testpod.local/soap/CalculateTotal"/>
      <input><soap:body use="literal"/></input>
      <output><soap:body use="literal"/></output>
    </operation>
  </binding>
  <service name="TestPodOrderService">
    <port name="OrderPort" binding="tns:OrderBinding">
      <soap:address location="https://localhost:8443/soap"/>
    </port>
  </service>
</definitions>"#;

    let mut res = (StatusCode::OK, wsdl).into_response();
    res.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/xml; charset=utf-8"),
    );
    res
}

pub async fn handle_soap(body: Bytes) -> Response {
    let xml_str = match std::str::from_utf8(&body) {
        Ok(s) => s,
        Err(_) => return soap_fault("soap:Client", "SOAP payload must be valid UTF-8"),
    };

    let mut reader = Reader::from_str(xml_str);
    reader.config_mut().trim_text(true);

    let mut current_tag = String::new();
    let mut order_id = String::new();
    let mut price: f64 = 0.0;
    let mut quantity: f64 = 0.0;
    let mut op = String::new();

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let raw = String::from_utf8_lossy(e.name().as_ref()).into_owned();
                let local = raw.split(':').next_back().unwrap_or(&raw).to_string();
                if local == "GetOrderStatus" || local == "GetOrderStatusRequest" {
                    op = "GetOrderStatus".to_string();
                } else if local == "CalculateTotal" || local == "CalculateTotalRequest" {
                    op = "CalculateTotal".to_string();
                }
                current_tag = local;
            }
            Ok(Event::Text(e)) => {
                let txt = e.unescape().unwrap_or_default().into_owned();
                match current_tag.as_str() {
                    "orderId" => order_id = txt,
                    "price" => price = txt.parse().unwrap_or(0.0),
                    "quantity" => quantity = txt.parse().unwrap_or(0.0),
                    _ => {}
                }
            }
            Ok(Event::Eof) => break,
            Err(err) => {
                return soap_fault("soap:Client", &format!("Malformed SOAP XML: {err}"));
            }
            _ => {}
        }
    }

    let now = Utc::now().to_rfc3339();
    let response_xml = match op.as_str() {
        "GetOrderStatus" => {
            let safe_id = if order_id.is_empty() {
                "UNKNOWN".to_string()
            } else {
                escape_xml(&order_id)
            };
            format!(
                r#"<?xml version="1.0" encoding="UTF-8"?>
<soap:Envelope xmlns:soap="http://schemas.xmlsoap.org/soap/envelope/">
  <soap:Body>
    <GetOrderStatusResponse xmlns="http://testpod.local/soap">
      <orderId>{safe_id}</orderId>
      <status>CONFIRMED</status>
      <updatedAt>{now}</updatedAt>
    </GetOrderStatusResponse>
  </soap:Body>
</soap:Envelope>"#
            )
        }
        "CalculateTotal" => {
            let total = price * quantity;
            format!(
                r#"<?xml version="1.0" encoding="UTF-8"?>
<soap:Envelope xmlns:soap="http://schemas.xmlsoap.org/soap/envelope/">
  <soap:Body>
    <CalculateTotalResponse xmlns="http://testpod.local/soap">
      <price>{price:.2}</price>
      <quantity>{quantity}</quantity>
      <total>{total:.2}</total>
      <currency>USD</currency>
      <calculatedAt>{now}</calculatedAt>
    </CalculateTotalResponse>
  </soap:Body>
</soap:Envelope>"#
            )
        }
        _ => {
            return soap_fault(
                "soap:Client",
                "Unknown SOAP operation. Supported: GetOrderStatus, CalculateTotal",
            );
        }
    };

    let mut res = (StatusCode::OK, response_xml).into_response();
    res.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/xml; charset=utf-8"),
    );
    res
}

fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn soap_fault(code: &str, reason: &str) -> Response {
    let safe_code = escape_xml(code);
    let safe_reason = escape_xml(reason);
    let fault = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<soap:Envelope xmlns:soap="http://schemas.xmlsoap.org/soap/envelope/">
  <soap:Body>
    <soap:Fault>
      <faultcode>{safe_code}</faultcode>
      <faultstring>{safe_reason}</faultstring>
    </soap:Fault>
  </soap:Body>
</soap:Envelope>"#
    );
    let mut res = (StatusCode::INTERNAL_SERVER_ERROR, fault).into_response();
    res.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/xml; charset=utf-8"),
    );
    res
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_escape_xml_prevents_injection() {
        assert_eq!(
            escape_xml("<script>&\"'</script>"),
            "&lt;script&gt;&amp;&quot;&apos;&lt;/script&gt;"
        );
    }
}
