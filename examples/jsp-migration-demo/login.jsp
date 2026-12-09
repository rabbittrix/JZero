<%@ page session="false" %>
<html>
<body>
  <form action="welcome.jsp" method="get">
    <label>User id <input name="uid" type="text"/></label>
    <input type="hidden" name="csrf" value="${param.csrf}"/>
    <button type="submit">Continue</button>
  </form>
</body>
</html>